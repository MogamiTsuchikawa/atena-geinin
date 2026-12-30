//! Jackcess（独立した実装）で生成したダミーファイルを読み、復号と行の解釈を確認する。
use atena_geinin_lib::model::read_ata;

const DUMMY: &[u8] = include_bytes!("fixtures/dummy.ata");

#[test]
fn reads_encoded_dummy_ata() {
    let (app, list) = read_ata(DUMMY.to_vec()).unwrap();
    assert_eq!(app, "宛名職人2019");
    assert_eq!(list.len(), 59, "60件中1件は削除済み");
    let find = |n: &str| list.iter().find(|c| c.name == n);
    assert!(find("見本 一郎5").is_none());

    let c = &list[0];
    assert_eq!((c.name.as_str(), c.furigana.as_str()), ("見本 一郎1", "みほん 001"));
    assert_eq!((c.title.as_str(), c.joint_name.as_str()), ("様", "花子"));
    assert_eq!((c.home_zip.as_str(), c.home_address1.as_str()), ("9990001", "架空県見本市一丁目"));
    assert_eq!(c.home_email, "dummy1@example.com");
    assert_eq!(c.memo1, "短いメモ");
    assert_eq!(c.group_name, "親戚");
    assert_eq!(c.address_kind, "home");
    assert_eq!(c.extra["Birthday"], "1980-01-02");
    assert_eq!(c.extra["T1"], "1");
    assert!(!c.extra.contains_key("Flag"));
    assert_eq!(list[1].extra["Flag"], "1");

    assert_eq!(list[1].memo1, "中".repeat(1000));
    assert_eq!(list[2].memo1, "長".repeat(9000));
    let moved = find("見本 一郎7").unwrap();
    assert_eq!(moved.memo5, "移".repeat(200));
    assert_eq!(moved.home_address2, "1-2-7");
}

#[test]
fn corrupted_files_return_errors_instead_of_panicking() {
    for step in [4096usize, 4099, 7919] {
        let mut d = DUMMY.to_vec();
        for i in (4096..d.len()).step_by(step) {
            d[i] ^= 0x5a;
        }
        let _ = read_ata(d);
    }
    for pages in 0..DUMMY.len() / 4096 {
        let _ = read_ata(DUMMY[..pages * 4096].to_vec());
    }
}
