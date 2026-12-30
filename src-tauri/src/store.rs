use crate::model::{COLUMNS, Contact};
use rusqlite::{Connection, OptionalExtension, Row, params_from_iter, types::Value};
use std::{collections::HashSet, path::Path};

pub type Result<T> = std::result::Result<T, String>;
fn e(err: impl std::fmt::Display) -> String {
    format!("データベースエラー: {err}")
}

pub struct Store {
    conn: Connection,
}

fn all_columns() -> Vec<&'static str> {
    COLUMNS.iter().copied().chain(["address_kind", "printed_at", "extra"]).collect()
}

fn from_row(row: &Row) -> rusqlite::Result<Contact> {
    let mut c = Contact { id: row.get("id")?, ..Default::default() };
    for col in COLUMNS {
        c.set(col, row.get(*col)?);
    }
    c.address_kind = row.get("address_kind")?;
    c.printed_at = row.get("printed_at")?;
    c.extra = serde_json::from_str(&row.get::<_, String>("extra")?).unwrap_or_default();
    Ok(c)
}

fn to_values(c: &Contact) -> Result<Vec<Value>> {
    let mut v: Vec<Value> = c.values().into_iter().map(|s| Value::Text(s.into())).collect();
    v.push(Value::Text(c.address_kind.clone()));
    v.push(Value::Text(c.printed_at.clone()));
    v.push(Value::Text(serde_json::to_string(&c.extra).map_err(e)?));
    Ok(v)
}

fn insert(conn: &Connection, c: &Contact) -> Result<i64> {
    let cols = all_columns();
    let marks = vec!["?"; cols.len()].join(",");
    let sql = format!("INSERT INTO contacts ({}) VALUES ({marks})", cols.join(","));
    conn.prepare_cached(&sql).map_err(e)?.execute(params_from_iter(to_values(c)?)).map_err(e)?;
    Ok(conn.last_insert_rowid())
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path).map_err(e)?)
    }

    fn init(conn: Connection) -> Result<Self> {
        let cols: String =
            COLUMNS.iter().map(|c| format!("{c} TEXT NOT NULL DEFAULT '',")).collect();
        conn.execute_batch(&format!(
            "PRAGMA secure_delete=ON;
             CREATE TABLE IF NOT EXISTS contacts (
                id INTEGER PRIMARY KEY AUTOINCREMENT, {cols}
                address_kind TEXT NOT NULL DEFAULT 'home',
                printed_at TEXT NOT NULL DEFAULT '',
                extra TEXT NOT NULL DEFAULT '{{}}');
             CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);"
        ))
        .map_err(e)?;
        if !conn.column_exists(None, "contacts", "joint_titles").map_err(e)? {
            conn.execute("ALTER TABLE contacts ADD COLUMN joint_titles TEXT NOT NULL DEFAULT ''", [])
                .map_err(e)?;
        }
        Ok(Self { conn })
    }

    pub fn list(&self) -> Result<Vec<Contact>> {
        let mut st = self
            .conn
            .prepare("SELECT * FROM contacts ORDER BY furigana = '', furigana, name, id")
            .map_err(e)?;
        let rows = st.query_map([], from_row).map_err(e)?;
        rows.collect::<rusqlite::Result<_>>().map_err(e)
    }

    pub fn save(&self, c: &Contact) -> Result<i64> {
        if c.id == 0 {
            return insert(&self.conn, c);
        }
        let sets = all_columns().iter().map(|c| format!("{c}=?")).collect::<Vec<_>>().join(",");
        let mut v = to_values(c)?;
        v.push(Value::Integer(c.id));
        let n = self
            .conn
            .execute(&format!("UPDATE contacts SET {sets} WHERE id=?"), params_from_iter(v))
            .map_err(e)?;
        if n == 0 { Err("保存先の住所データが見つかりません".into()) } else { Ok(c.id) }
    }

    pub fn delete(&mut self, ids: &[i64]) -> Result<()> {
        let tx = self.conn.transaction().map_err(e)?;
        for id in ids {
            tx.execute("DELETE FROM contacts WHERE id=?", [id]).map_err(e)?;
        }
        tx.commit().map_err(e)
    }

    /// まとめて追加する。既存と全項目が同じものは飛ばし、(追加数, 重複数)を返す
    pub fn import(&mut self, contacts: &[Contact]) -> Result<(usize, usize)> {
        let key = |c: &Contact| c.values().join("\u{1f}");
        let mut seen: HashSet<String> = self.list()?.iter().map(key).collect();
        let tx = self.conn.transaction().map_err(e)?;
        let mut added = 0;
        for c in contacts {
            if seen.insert(key(c)) {
                insert(&tx, c)?;
                added += 1;
            }
        }
        tx.commit().map_err(e)?;
        Ok((added, contacts.len() - added))
    }

    pub fn mark_printed(&mut self, ids: &[i64], printed: bool) -> Result<()> {
        let value = if printed { "datetime('now','localtime')" } else { "''" };
        let tx = self.conn.transaction().map_err(e)?;
        for id in ids {
            tx.execute(&format!("UPDATE contacts SET printed_at={value} WHERE id=?"), [id])
                .map_err(e)?;
        }
        tx.commit().map_err(e)
    }

    pub fn settings(&self) -> Result<Option<String>> {
        self.conn
            .query_row("SELECT value FROM settings WHERE key='app'", [], |r| r.get(0))
            .optional()
            .map_err(e)
    }

    pub fn save_settings(&self, json: &str) -> Result<()> {
        self.conn
            .execute("INSERT OR REPLACE INTO settings VALUES ('app', ?)", [json])
            .map(|_| ())
            .map_err(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_joint_titles_to_existing_address_book() {
        let mut s = Store::init(Connection::open_in_memory().unwrap()).unwrap();
        let mut c = Contact {
            name: "見本 一郎".into(),
            title: "先生".into(),
            joint_name: "花子、次郎".into(),
            ..Default::default()
        };
        c.id = s.save(&c).unwrap();
        s.conn.execute("ALTER TABLE contacts DROP COLUMN joint_titles", []).unwrap();
        s = Store::init(s.conn).unwrap();
        assert_eq!(s.list().unwrap(), vec![c.clone()]);
        c.joint_titles = "様、先生".into();
        s.save(&c).unwrap();
        assert_eq!(Store::init(s.conn).unwrap().list().unwrap(), vec![c]);
    }

    #[test]
    fn crud_import_and_print_mark() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.sqlite3");
        let mut s = Store::open(&path).unwrap();
        let mut c = Contact { name: "見本 一郎".into(), address_kind: "home".into(), ..Default::default() };
        c.id = s.save(&c).unwrap();
        c.memo5 = "更新".into();
        s.save(&c).unwrap();
        let other = Contact { name: "見本 二郎".into(), ..Default::default() };
        assert_eq!(s.import(&[c.clone(), other]).unwrap(), (1, 1));
        s.mark_printed(&[c.id], true).unwrap();
        drop(s);

        let mut s = Store::open(&path).unwrap(); // 再起動後も残る
        let list = s.list().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].memo5, "更新");
        assert!(!list[0].printed_at.is_empty() && list[1].printed_at.is_empty());
        s.mark_printed(&[c.id], false).unwrap();
        s.delete(&[list[1].id]).unwrap();
        assert_eq!(s.list().unwrap(), vec![c.clone()]);
        s.delete(&[c.id]).unwrap();
        assert!(s.save(&c).is_err());
    }
}
