use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// 1項目 = (構造体フィールド / DB列名, 宛名職人の列名, CSV見出し, CSV見出しの別名)
macro_rules! contact_fields {
    ($($f:ident, $ata:literal, $csv:literal, [$($alias:literal),*];)*) => {
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct Contact {
            pub id: i64,
            $(pub $f: String,)*
            /// "home" または "office"
            pub address_kind: String,
            /// 印刷済み日時。空なら未印刷
            pub printed_at: String,
            /// 対応する項目がない取り込み元の列
            pub extra: BTreeMap<String, String>,
        }
        pub const COLUMNS: &[&str] = &[$(stringify!($f)),*];
        pub const CSV_HEADERS: &[&str] = &[$($csv),*];
        const NAMES: &[(&str, &[&str])] = &[$((stringify!($f), &[$ata, $csv, $($alias),*])),*];
        impl Contact {
            pub fn values(&self) -> Vec<&str> { vec![$(self.$f.as_str()),*] }
            pub fn set(&mut self, column: &str, value: String) {
                match column { $(stringify!($f) => self.$f = value,)* _ => {} }
            }
        }
    };
}

contact_fields! {
    furigana, "Furigana", "ふりがな", ["フリガナ", "氏名(ふりがな)", "氏名（ふりがな）", "氏名(フリガナ)", "氏名（フリガナ）", "氏名カナ"];
    name, "Name", "氏名", ["名前", "お名前", "宛名"];
    title, "Title", "敬称", [];
    joint_name, "JointName", "連名", ["連名1"];
    joint_titles, "JointTitles", "連名敬称", ["連名の敬称"];
    home_zip, "HomeZIP", "自宅郵便番号", ["郵便番号", "〒", "自宅〒", "郵便番号(自宅)", "郵便番号（自宅）"];
    home_address1, "HomeAddress1", "自宅住所1", ["住所1", "住所", "自宅住所"];
    home_address2, "HomeAddress2", "自宅住所2", ["住所2"];
    home_address3, "HomeAddress3", "自宅住所3", ["住所3"];
    home_tel, "HomeTEL", "自宅電話番号", ["電話番号", "電話", "TEL", "自宅電話", "自宅TEL"];
    home_email, "HomeEMail", "自宅メール", ["メール", "メールアドレス", "Email", "E-mail"];
    office_name, "OfficeName", "会社名", ["勤務先", "勤務先名"];
    office_zip, "OfficeZIP", "会社郵便番号", ["勤務先郵便番号", "会社〒"];
    office_address1, "OfficeAddress1", "会社住所1", ["会社住所", "勤務先住所", "勤務先住所1"];
    office_address2, "OfficeAddress2", "会社住所2", ["勤務先住所2"];
    office_address3, "OfficeAddress3", "会社住所3", ["勤務先住所3"];
    memo1, "Memo1", "メモ1", ["メモ", "備考"];
    memo2, "Memo2", "メモ2", ["備考2"];
    memo3, "Memo3", "メモ3", ["備考3"];
    memo4, "Memo4", "メモ4", ["備考4"];
    memo5, "Memo5", "メモ5", ["備考5"];
    group_name, "GroupName", "グループ", ["グループ名", "分類"];
}

pub const H_KIND: &str = "宛先区分";
pub const H_PRINTED: &str = "印刷済み日時";
pub const H_EXTRA: &str = "その他(JSON)";

/// 見出し（宛名職人の列名・CSV見出し・別名）から項目名を引く
fn column_for(header: &str) -> Option<&'static str> {
    let normalize = |s: &str| {
        s.chars()
            .filter(|c| !c.is_whitespace())
            .map(|c| match c {
                '！'..='～' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
                c => c,
            })
            .collect::<String>()
            .to_lowercase()
    };
    let h = normalize(header);
    NAMES.iter().find(|(_, names)| names.iter().any(|n| normalize(n) == h)).map(|(c, _)| *c)
}

pub fn recognizes(header: &str) -> bool {
    column_for(header).is_some()
}

impl Contact {
    /// 列名→値の組から作る。対応しない列は捨てずextraへ残す
    pub fn from_pairs(pairs: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut c = Self::default();
        for (key, value) in pairs {
            let value = value.trim().to_string();
            if value.is_empty() {
                continue;
            }
            match key.trim() {
                H_KIND => c.address_kind = if value == "会社" { "office" } else { "home" }.into(),
                H_PRINTED => c.printed_at = value,
                H_EXTRA => match serde_json::from_str::<BTreeMap<String, String>>(&value) {
                    Ok(m) => c.extra.extend(m),
                    Err(_) => {
                        c.extra.insert(H_EXTRA.into(), value);
                    }
                },
                k => match column_for(k) {
                    Some(col) => c.set(col, value),
                    None => {
                        c.extra.insert(k.to_string(), value);
                    }
                },
            }
        }
        // 「姓」「名」が分かれているCSVに対応
        for (target, sei, mei) in [
            ("name", ["姓", "氏"], "名"),
            ("furigana", ["姓(ふりがな)", "セイ"], "メイ"),
        ] {
            let current = if target == "name" { &c.name } else { &c.furigana };
            if current.is_empty() {
                let family = sei.iter().find_map(|k| c.extra.remove(*k));
                let given = c.extra.remove(mei);
                let joined = [family, given].into_iter().flatten().collect::<Vec<_>>().join(" ");
                c.set(target, joined);
            }
        }
        c.normalize();
        c
    }

    pub fn normalize(&mut self) {
        if self.address_kind != "home" && self.address_kind != "office" {
            let home = !self.home_address1.is_empty() || !self.home_zip.is_empty();
            let office = !self.office_address1.is_empty() || !self.office_zip.is_empty();
            self.address_kind = if !home && office { "office" } else { "home" }.into();
        }
    }

    /// 取り込む価値のある行か（IDや既定値だけの行を除く）
    pub fn has_identity(&self) -> bool {
        [&self.name, &self.office_name, &self.home_address1, &self.office_address1]
            .iter()
            .any(|s| !s.is_empty())
    }
}

/// 宛名職人ファイル → (アプリ名, 連絡先)
pub fn read_ata(data: Vec<u8>) -> Result<(String, Vec<Contact>), String> {
    let db = crate::jet::Db::open(data)?;
    let rows = db.read_table("AdrsItem")?.ok_or("住所録テーブル（AdrsItem）が見つかりません")?;
    // バージョン表示は補助情報なので、読めなくても取り込みは続ける
    let app = db
        .read_table("AdrsVer")
        .ok()
        .flatten()
        .and_then(|r| r.first().and_then(|r| r.get("AppName").cloned()))
        .unwrap_or_default();
    let order = |r: &HashMap<String, String>| r.get("ID").and_then(|v| v.parse::<i64>().ok());
    let mut rows = rows;
    rows.sort_by_key(order);
    let contacts = rows.into_iter().map(Contact::from_pairs).filter(Contact::has_identity).collect();
    Ok((app, contacts))
}
