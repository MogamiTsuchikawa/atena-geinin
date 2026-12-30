mod csv_io;
mod fonts;
mod jet;
pub mod model;
mod print;
#[cfg(windows)]
mod print_windows;
mod store;

use model::Contact;
use serde::Serialize;
use std::{path::PathBuf, sync::Mutex};
use store::Store;
use tauri::{Manager, State, WebviewWindow};

type Res<T> = Result<T, String>;
struct Db(Mutex<Store>);

impl Db {
    fn with<T>(&self, f: impl FnOnce(&mut Store) -> Res<T>) -> Res<T> {
        f(&mut *self.0.lock().map_err(|_| "データベースを利用できません")?)
    }
}

#[derive(Serialize)]
struct ImportResult {
    source: String,
    added: usize,
    skipped: usize,
}

#[tauri::command]
fn list_contacts(db: State<Db>) -> Res<Vec<Contact>> {
    db.with(|s| s.list())
}

#[tauri::command]
fn save_contact(db: State<Db>, mut contact: Contact) -> Res<i64> {
    contact.normalize();
    db.with(|s| s.save(&contact))
}

#[tauri::command]
fn delete_contacts(db: State<Db>, ids: Vec<i64>) -> Res<()> {
    db.with(|s| s.delete(&ids))
}

#[tauri::command]
fn mark_printed(db: State<Db>, ids: Vec<i64>, printed: bool) -> Res<()> {
    db.with(|s| s.mark_printed(&ids, printed))
}

#[tauri::command(async)]
fn import_file(db: State<Db>, path: PathBuf) -> Res<ImportResult> {
    let data = std::fs::read(&path).map_err(|e| format!("ファイルを開けません: {e}"))?;
    // 拡張子ではなく中身で判定する
    let (source, contacts) = if data.get(4..19) == Some(b"Standard Jet DB") {
        model::read_ata(data)?
    } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("csv")) {
        ("CSV".into(), csv_io::read(&data)?)
    } else {
        return Err("対応していないファイルです（CSV / .ata / .a@@）".into());
    };
    let (added, skipped) = db.with(|s| s.import(&contacts))?;
    Ok(ImportResult { source, added, skipped })
}

#[tauri::command(async)]
fn export_csv(db: State<Db>, path: PathBuf) -> Res<usize> {
    let list = db.with(|s| s.list())?;
    std::fs::write(&path, csv_io::write(&list)?).map_err(|e| format!("書き出せません: {e}"))?;
    Ok(list.len())
}

#[tauri::command]
fn load_settings(db: State<Db>) -> Res<Option<String>> {
    db.with(|s| s.settings())
}

#[tauri::command]
fn save_settings(db: State<Db>, json: String) -> Res<()> {
    db.with(|s| s.save_settings(&json))
}

#[tauri::command(async)]
fn print_postcards(window: WebviewWindow, pdf_path: Option<String>) -> Res<bool> {
    print::print(&window, pdf_path)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // ATENA_DB: 動作確認用に保存先を差し替える
            let path = match std::env::var_os("ATENA_DB") {
                Some(p) => PathBuf::from(p),
                None => {
                    let dir = app.path().app_data_dir()?;
                    std::fs::create_dir_all(&dir)?;
                    dir.join("atena.sqlite3")
                }
            };
            app.manage(Db(Mutex::new(Store::open(&path)?)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_contacts,
            save_contact,
            delete_contacts,
            mark_printed,
            import_file,
            export_csv,
            load_settings,
            save_settings,
            print_postcards,
            fonts::list_fonts
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
