use serde::Serialize;

#[derive(Serialize)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct Font {
    /// CSSのfont-familyに使う名前
    family: String,
    /// 画面に出す名前
    label: String,
}

/// 宛名に使える（かな・漢字・日本で作られた漢字を含む）フォントの一覧
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn list_fonts() -> Vec<Font> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSFont, NSFontManager};
    use objc2_foundation::NSString;

    let Some(mtm) = MainThreadMarker::new() else { return Vec::new() };
    let manager = NSFontManager::sharedFontManager(mtm);
    let mut out = Vec::new();
    for family in manager.availableFontFamilies() {
        let name = family.to_string();
        // 中国語フォントは日本の漢字も含むが字形が違うため、宛名の候補から外す
        let chinese = [" SC", " TC", " HK", " MO", " GB"].iter().any(|x| name.ends_with(x))
            || name.starts_with("ST")
            || name == "Arial Unicode MS";
        if name.starts_with('.') || chinese {
            continue;
        }
        // ファミリー名で引けないフォントは、属する書体の名前で引く
        let font = NSFont::fontWithName_size(&family, 12.0).or_else(|| {
            let members = manager.availableMembersOfFontFamily(&family)?;
            let first = members.firstObject()?.firstObject()?;
            NSFont::fontWithName_size(first.downcast_ref::<NSString>()?, 12.0)
        });
        let Some(font) = font else { continue };
        let chars = font.coveredCharacterSet();
        if "あ様働込辻榊〒".chars().all(|c| chars.longCharacterIsMember(c as u32)) {
            let label = manager.localizedNameForFamily_face(&family, None).to_string();
            out.push(Font { family: name, label });
        }
    }
    out.sort_by(|a, b| a.label.cmp(&b.label));
    out
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn list_fonts() -> Vec<Font> {
    Vec::new()
}
