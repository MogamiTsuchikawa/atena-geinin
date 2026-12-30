use crate::model::{CSV_HEADERS, Contact, H_EXTRA, H_KIND, H_PRINTED, recognizes};

fn decode(data: &[u8]) -> Result<String, String> {
    // BOM（UTF-8 / UTF-16）があれば従い、なければUTF-8 → Shift_JISの順に試す
    if let Some((enc, _)) = encoding_rs::Encoding::for_bom(data) {
        return Ok(enc.decode(data).0.into_owned());
    }
    if let Ok(s) = std::str::from_utf8(data) {
        return Ok(s.to_string());
    }
    let (s, _, bad) = encoding_rs::SHIFT_JIS.decode(data);
    if bad {
        return Err("文字コードを判別できません（UTF-8またはShift_JISで保存してください）".into());
    }
    Ok(s.into_owned())
}

pub fn read(data: &[u8]) -> Result<Vec<Contact>, String> {
    let text = decode(data)?;
    let mut r = csv::ReaderBuilder::new().flexible(true).from_reader(text.as_bytes());
    let headers = r.headers().map_err(|e| e.to_string())?.clone();
    if !headers.iter().any(|h| recognizes(h) || h.trim() == "姓") {
        return Err("1行目に「氏名」「住所1」などの見出しが見つかりません".into());
    }
    let mut out = Vec::new();
    for rec in r.records() {
        let rec = rec.map_err(|e| format!("CSVの読み込みに失敗しました: {e}"))?;
        let pairs = rec.iter().enumerate().map(|(i, v)| {
            let h = headers.get(i).filter(|h| !h.trim().is_empty());
            (h.map_or_else(|| format!("列{}", i + 1), str::to_string), v.to_string())
        });
        let c = Contact::from_pairs(pairs);
        if c.has_identity() {
            out.push(c);
        }
    }
    Ok(out)
}

/// Excelで文字化けしないようBOM付きUTF-8で書き出す
pub fn write(contacts: &[Contact]) -> Result<Vec<u8>, String> {
    let mut w = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_writer(b"\xef\xbb\xbf".to_vec());
    let err = |e: csv::Error| e.to_string();
    w.write_record(CSV_HEADERS.iter().chain(&[H_KIND, H_PRINTED, H_EXTRA])).map_err(err)?;
    for c in contacts {
        let extra = if c.extra.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&c.extra).map_err(|e| e.to_string())?
        };
        let kind = if c.address_kind == "office" { "会社" } else { "自宅" };
        let mut rec = c.values();
        rec.extend([kind, &c.printed_at, &extra]);
        w.write_record(rec).map_err(err)?;
    }
    w.into_inner().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_bom_quotes_and_extra() {
        let mut c = Contact { name: "見本 一郎".into(), title: "様".into(), ..Default::default() };
        c.joint_name = "花子、次郎".into();
        c.joint_titles = "先生、様".into();
        c.home_zip = "0010001".into();
        c.home_address1 = "架空県,見本市\"1-2\"".into();
        c.memo1 = "改行\nあり".into();
        c.address_kind = "home".into();
        c.printed_at = "2026-12-01 10:00:00".into();
        c.extra.insert("T1".into(), "1".into());
        let bytes = write(std::slice::from_ref(&c)).unwrap();
        assert!(bytes.starts_with(b"\xef\xbb\xbf"));
        assert_eq!(read(&bytes).unwrap(), vec![c]);
    }

    #[test]
    fn shift_jis_aliases_and_split_names() {
        let src = "姓,名,郵便番号,住所１,年齢\r\n見本,花子,001-0001,架空県見本市,20\r\n,,,,\r\n";
        let (b, _, _) = encoding_rs::SHIFT_JIS.encode(src);
        let v = read(&b).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].name, "見本 花子");
        assert_eq!(v[0].home_zip, "001-0001");
        assert_eq!(v[0].home_address1, "架空県見本市");
        assert_eq!(v[0].extra["年齢"], "20");
    }

    #[test]
    fn rejects_unrelated_csv() {
        assert!(read(b"a,b\n1,2\n").is_err());
    }
}
