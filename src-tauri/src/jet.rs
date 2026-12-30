//! Jet 4 (Access 2000〜2003) データベースの最小限の読み取り専用リーダー。
//!
//! 宛名職人の .ata / .a@@ は「ページ単位でRC4エンコードされたJet DB」なので、
//! 復号してから指定テーブルの全行を取り出す。壊れたファイルでもpanicしないよう、
//! バイト参照は必ず範囲チェック付きのヘルパーを通す。

use std::collections::{HashMap, HashSet};

const PAGE: usize = 4096;
const HEADER_KEY: [u8; 4] = [0xC7, 0xDA, 0x39, 0x6B];

pub type Result<T> = std::result::Result<T, String>;
pub type Row = HashMap<String, String>;

fn rc4(key: &[u8], data: &mut [u8]) {
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    for b in data {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[i as usize]);
        s.swap(i as usize, j as usize);
        *b ^= s[s[i as usize].wrapping_add(s[j as usize]) as usize];
    }
}

fn bytes(b: &[u8], at: usize, len: usize) -> Result<&[u8]> {
    at.checked_add(len)
        .and_then(|end| b.get(at..end))
        .ok_or_else(|| "ファイルが壊れています（範囲外の参照）".to_string())
}
fn u8_at(b: &[u8], at: usize) -> Result<u8> {
    Ok(bytes(b, at, 1)?[0])
}
fn u16_at(b: &[u8], at: usize) -> Result<usize> {
    let x = bytes(b, at, 2)?;
    Ok(u16::from_le_bytes([x[0], x[1]]) as usize)
}
fn u32_at(b: &[u8], at: usize) -> Result<u32> {
    let x = bytes(b, at, 4)?;
    Ok(u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
}
/// 行ポインタ（下位1バイト=行番号、上位3バイト=ページ番号）
fn row_ptr(b: &[u8], at: usize) -> Result<(usize, usize)> {
    let v = u32_at(b, at)? as usize;
    Ok((v >> 8, v & 0xff))
}

#[derive(Debug, Clone)]
struct Column {
    name: String,
    kind: u8,
    number: usize,
    var_index: usize,
    fixed_offset: usize,
    size: usize,
    fixed: bool,
    scale: u8,
}

struct Table {
    page: usize,
    columns: Vec<Column>,
    usage_map: (usize, usize),
}

pub struct Db {
    data: Vec<u8>,
}

impl Db {
    pub fn open(mut data: Vec<u8>) -> Result<Self> {
        if data.len() < PAGE * 3 || bytes(&data, 4, 15)? != b"Standard Jet DB" {
            return Err("宛名職人の住所録（Jetデータベース）として認識できませんでした".into());
        }
        if data[0x14] != 1 {
            return Err(format!(
                "未対応のJetバージョンです（{}）。Jet 4形式のみ読み込めます",
                data[0x14]
            ));
        }
        rc4(&HEADER_KEY, &mut data[0x18..0x18 + 128]);
        let key = u32_at(&data, 0x3e)?;
        if key != 0 {
            for (n, page) in data.chunks_mut(PAGE).enumerate().skip(1) {
                rc4(&(key ^ n as u32).to_le_bytes(), page);
            }
        }
        if data[PAGE * 2] != 2 {
            return Err("ファイルの復号に失敗しました（対応していない形式の可能性があります）".into());
        }
        Ok(Self { data })
    }

    fn page(&self, n: usize) -> Result<&[u8]> {
        let at = n.checked_mul(PAGE).ok_or("ページ番号が不正です")?;
        bytes(&self.data, at, PAGE)
    }

    /// ページ内の行の範囲とフラグを返す
    fn row_slice(&self, page: usize, row: usize) -> Result<(usize, &[u8])> {
        let p = self.page(page)?;
        let raw = u16_at(p, 14 + row * 2)?;
        let start = raw & 0x1fff;
        let end = if row == 0 { PAGE } else { u16_at(p, 12 + row * 2)? & 0x1fff };
        let slice = p.get(start..end).ok_or("行の位置が不正です")?;
        Ok((raw & 0xe000, slice))
    }

    fn table(&self, page: usize) -> Result<Table> {
        // 列数の多いテーブルは定義が複数ページにまたがる
        let mut def = self.page(page)?.to_vec();
        if def[0] != 2 {
            return Err("テーブル定義が見つかりません".into());
        }
        let mut seen = HashSet::from([page]);
        let mut next = u32_at(&def, 4)? as usize;
        while next != 0 {
            if !seen.insert(next) {
                return Err("テーブル定義が循環しています".into());
            }
            let p = self.page(next)?;
            next = u32_at(p, 4)? as usize;
            def.extend_from_slice(&p[8..]);
        }
        let n_cols = u16_at(&def, 45)?;
        let n_real_idx = u32_at(&def, 51)? as usize;
        let (map_page, map_row) = row_ptr(&def, 55)?;
        let base = n_real_idx
            .checked_mul(12)
            .and_then(|n| n.checked_add(63))
            .ok_or("テーブル定義が不正です")?;
        let mut name_at = base + n_cols * 25;
        let mut columns = Vec::with_capacity(n_cols);
        for i in 0..n_cols {
            let c = bytes(&def, base + i * 25, 25)?;
            let len = u16_at(&def, name_at)?;
            let name = utf16(bytes(&def, name_at + 2, len)?);
            name_at += 2 + len;
            columns.push(Column {
                name,
                kind: c[0],
                number: u16_at(c, 5)?,
                var_index: u16_at(c, 7)?,
                scale: c[12],
                fixed: c[15] & 1 != 0,
                fixed_offset: u16_at(c, 21)?,
                size: u16_at(c, 23)?,
            });
        }
        Ok(Table { page, columns, usage_map: (map_page, map_row) })
    }

    /// テーブルが使用中のページ一覧（解放済みページの古い行を拾わないために使う）
    fn used_pages(&self, t: &Table) -> Result<Vec<usize>> {
        let (_, map) = self.row_slice(t.usage_map.0, t.usage_map.1)?;
        let mut out = Vec::new();
        let mut scan = |bits: &[u8], first: usize| {
            for (i, b) in bits.iter().enumerate() {
                for bit in 0..8 {
                    if b & (1 << bit) != 0 {
                        out.push(first + i * 8 + bit);
                    }
                }
            }
        };
        match u8_at(map, 0)? {
            0 => scan(&map[5.min(map.len())..], u32_at(map, 1)? as usize),
            1 => {
                for (i, p) in map[1..].as_chunks::<4>().0.iter().enumerate() {
                    let p = u32_at(p, 0)? as usize;
                    if p != 0 {
                        scan(&self.page(p)?[4..], i * (PAGE - 4) * 8);
                    }
                }
            }
            k => return Err(format!("未対応の使用ページマップです（{k}）")),
        }
        Ok(out)
    }

    fn rows(&self, t: &Table) -> Result<Vec<Row>> {
        let mut out = Vec::new();
        for n in self.used_pages(t)? {
            let p = self.page(n)?;
            if p[0] != 1 || u32_at(p, 4)? as usize != t.page {
                continue;
            }
            for r in 0..u16_at(p, 12)? {
                let (flags, mut row) = self.row_slice(n, r)?;
                if flags & 0x8000 != 0 {
                    continue; // 削除済み
                }
                if flags & 0x4000 != 0 {
                    // 別ページへ移動した行
                    let (pp, rr) = row_ptr(row, 0)?;
                    row = self.row_slice(pp, rr)?.1;
                }
                out.push(self.decode_row(t, row)?);
            }
        }
        Ok(out)
    }

    fn decode_row(&self, t: &Table, row: &[u8]) -> Result<Row> {
        let bad = || "行データが不正です".to_string();
        let n_cols = u16_at(row, 0)?;
        let mask_len = n_cols.div_ceil(8);
        let mask_at = row.len().checked_sub(mask_len).ok_or_else(bad)?;
        let has_var = t.columns.iter().any(|c| !c.fixed);
        let n_var = if has_var { u16_at(row, mask_at.checked_sub(2).ok_or_else(bad)?)? } else { 0 };
        let var_offset = |i: usize| -> Result<usize> {
            u16_at(row, mask_at.checked_sub(4 + i * 2).ok_or_else(bad)?)
        };
        let mut out = Row::new();
        for c in &t.columns {
            let set = c.number < n_cols && row[mask_at + c.number / 8] & (1 << (c.number % 8)) != 0;
            if c.kind == 1 {
                out.insert(c.name.clone(), if set { "1" } else { "" }.into());
                continue;
            }
            if !set {
                continue;
            }
            let raw = if c.fixed {
                bytes(row, 2 + c.fixed_offset, c.size)?
            } else {
                if c.var_index >= n_var {
                    continue;
                }
                let (a, b) = (var_offset(c.var_index)?, var_offset(c.var_index + 1)?);
                row.get(a..b).ok_or_else(bad)?
            };
            if let Some(v) = self.value(c, raw)? {
                out.insert(c.name.clone(), v);
            }
        }
        Ok(out)
    }

    fn value(&self, c: &Column, b: &[u8]) -> Result<Option<String>> {
        let arr8 = |b: &[u8]| -> Result<[u8; 8]> { Ok(bytes(b, 0, 8)?.try_into().unwrap()) };
        Ok(Some(match c.kind {
            2 => u8_at(b, 0)?.to_string(),
            3 => (u16_at(b, 0)? as u16 as i16).to_string(),
            4 => (u32_at(b, 0)? as i32).to_string(),
            5 => decimal(i64::from_le_bytes(arr8(b)?) as i128, 4),
            6 => f32::from_bits(u32_at(b, 0)?).to_string(),
            7 => f64::from_le_bytes(arr8(b)?).to_string(),
            8 => ole_date(f64::from_le_bytes(arr8(b)?)),
            10 => text(b),
            12 => text(&self.long_value(b)?),
            16 => {
                // 符号1バイト + 32bit語をビッグエンディアン順に並べた128bit整数
                let mut n = 0i128;
                for i in 0..4 {
                    n = (n << 32) | u32_at(b, 1 + i * 4)? as i128;
                }
                decimal(if b[0] & 0x80 != 0 { n.wrapping_neg() } else { n }, c.scale as usize)
            }
            _ => return Ok(None), // バイナリ・OLE・GUIDは住所録には不要
        }))
    }

    fn long_value(&self, b: &[u8]) -> Result<Vec<u8>> {
        let head = u32_at(b, 0)?;
        let len = (head & 0x00ff_ffff) as usize;
        match head >> 24 {
            0x80 => Ok(bytes(b, 12, len)?.to_vec()),
            0x40 => {
                let (p, r) = row_ptr(b, 4)?;
                Ok(bytes(self.row_slice(p, r)?.1, 0, len)?.to_vec())
            }
            0 => {
                let (mut p, mut r) = row_ptr(b, 4)?;
                let mut out = Vec::new();
                while p != 0 && out.len() < len {
                    let chunk = self.row_slice(p, r)?.1;
                    let body = chunk.get(4..).filter(|b| !b.is_empty());
                    out.extend_from_slice(body.ok_or("メモ欄のデータが不正です")?);
                    (p, r) = row_ptr(chunk, 0)?;
                }
                out.truncate(len);
                Ok(out)
            }
            f => Err(format!("未対応のメモ形式です（{f:#x}）")),
        }
    }

    /// 名前（大文字小文字を区別しない）でテーブルを読み込む
    pub fn read_table(&self, name: &str) -> Result<Option<Vec<Row>>> {
        let catalog = self.table(2)?;
        for row in self.rows(&catalog)? {
            let get = |k: &str| row.get(k).map(String::as_str).unwrap_or("");
            if get("Type") == "1" && get("Name").eq_ignore_ascii_case(name) {
                let id: i32 = get("Id").parse().map_err(|_| "テーブル一覧が不正です")?;
                let t = self.table((id & 0x00ff_ffff) as usize)?;
                return self.rows(&t).map(Some);
            }
        }
        Ok(None)
    }
}

fn utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    String::from_utf16_lossy(&units)
}

/// Jet 4のテキスト。FF FEで始まる場合は「Unicode圧縮」形式で、
/// 0x00が1バイト文字区間とUTF-16区間の切り替えを表す。
fn text(b: &[u8]) -> String {
    let Some(mut b) = b.strip_prefix(&[0xff, 0xfe]) else {
        return utf16(b);
    };
    let mut units = Vec::with_capacity(b.len());
    let mut compressed = true;
    while let Some(&first) = b.first() {
        if first == 0 {
            compressed = !compressed;
            b = &b[1..];
        } else if compressed {
            units.push(first as u16);
            b = &b[1..];
        } else if b.len() >= 2 {
            units.push(u16::from_le_bytes([first, b[1]]));
            b = &b[2..];
        } else {
            break;
        }
    }
    String::from_utf16_lossy(&units)
}

fn decimal(n: i128, scale: usize) -> String {
    let digits = format!("{:0>w$}", n.unsigned_abs(), w = scale + 1);
    let (int, frac) = digits.split_at(digits.len() - scale);
    let frac = frac.trim_end_matches('0');
    format!("{}{int}{}{frac}", if n < 0 { "-" } else { "" }, if frac.is_empty() { "" } else { "." })
}

/// OLE日付（1899-12-30からの日数）をYYYY-MM-DD[ HH:MM:SS]にする
fn ole_date(v: f64) -> String {
    if !v.is_finite() || v.abs() > 3_000_000.0 {
        return String::new();
    }
    let secs = ((v - v.trunc()).abs() * 86400.0).round() as i64;
    // civil_from_days（Howard Hinnant）: 1899-12-30はUnix epochの25569日前
    let z = v.trunc() as i64 + secs / 86400 - 25569 + 719_468;
    let secs = secs % 86400;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let date = format!("{y:04}-{m:02}-{d:02}");
    if secs == 0 {
        date
    } else {
        format!("{date} {:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rc4_known_vector() {
        let mut d = *b"Plaintext";
        rc4(b"Key", &mut d);
        assert_eq!(d, [0xBB, 0xF3, 0x16, 0xE8, 0xD9, 0x40, 0xAF, 0x0A, 0xD3]);
    }

    #[test]
    fn scalar_formats() {
        assert_eq!(ole_date(0.0), "1899-12-30");
        assert_eq!(ole_date(43831.5), "2020-01-01 12:00:00");
        assert_eq!(decimal(-12_5000, 4), "-12.5");
        assert_eq!(decimal(5, 4), "0.0005");
        assert_eq!(text(&[0xff, 0xfe, b'A', 0, 0x42, 0x30, 0, b'B']), "AあB");
    }

    #[test]
    fn rejects_garbage_without_panicking() {
        assert!(Db::open(vec![0; 10]).is_err());
        assert!(Db::open(vec![0x41; PAGE * 4]).is_err());
    }
}
