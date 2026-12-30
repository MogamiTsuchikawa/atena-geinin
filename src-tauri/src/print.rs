//! はがきサイズでの印刷。
//! WKWebViewの標準の印刷は用紙が既定（A4等）になるため、macOSでは
//! 用紙100×148mm・余白0を指定したNSPrintOperationを自前で作る。
//! Windowsはprint_windows.rs。
//! 戻り値は、利用者がキャンセルしたと分かったときだけfalse。

use tauri::WebviewWindow;

#[cfg(target_os = "macos")]
pub fn print(window: &WebviewWindow, pdf_path: Option<String>) -> Result<bool, String> {
    use objc2::{MainThreadMarker, runtime::ProtocolObject};
    use objc2_app_kit::{
        NSPrintInfo, NSPrintJobSavingURL, NSPrintSaveJob, NSPrintingPaginationMode, NSWindow,
    };
    use objc2_foundation::{NSCopying, NSPoint, NSRect, NSSize, NSString, NSURL};
    use objc2_web_kit::WKWebView;

    const MM: f64 = 72.0 / 25.4;
    let (tx, rx) = std::sync::mpsc::channel();
    window
        .with_webview(move |pw| {
            let result = (|| -> Result<(), String> {
                MainThreadMarker::new().ok_or("メインスレッド以外から印刷できません")?;
                // SAFETY: with_webviewはメインスレッドで有効なWKWebView/NSWindowを渡す
                unsafe {
                    let view = &*(pw.inner() as *const WKWebView);
                    let win = &*(pw.ns_window() as *const NSWindow);
                    let info = NSPrintInfo::sharedPrintInfo().copy();
                    let size = NSSize::new(100.0 * MM, 148.0 * MM);
                    info.setPaperSize(size);
                    info.setTopMargin(0.0);
                    info.setBottomMargin(0.0);
                    info.setLeftMargin(0.0);
                    info.setRightMargin(0.0);
                    info.setScalingFactor(1.0);
                    info.setHorizontallyCentered(false);
                    info.setVerticallyCentered(false);
                    info.setHorizontalPagination(NSPrintingPaginationMode::Automatic);
                    info.setVerticalPagination(NSPrintingPaginationMode::Automatic);
                    if let Some(path) = &pdf_path {
                        info.setJobDisposition(NSPrintSaveJob);
                        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
                        info.dictionary()
                            .setObject_forKey(&url, ProtocolObject::from_ref(NSPrintJobSavingURL));
                    }
                    let op = view.printOperationWithPrintInfo(&info);
                    op.setShowsPrintPanel(pdf_path.is_none());
                    op.setShowsProgressPanel(pdf_path.is_none());
                    // frameを与えないとWKWebViewの印刷結果が白紙になる
                    if let Some(v) = op.view() {
                        v.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), size));
                    }
                    op.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
                        win,
                        None,
                        None,
                        std::ptr::null_mut(),
                    );
                }
                Ok(())
            })();
            let _ = tx.send(result);
        })
        .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?.map(|()| true)
}

#[cfg(windows)]
pub fn print(window: &WebviewWindow, pdf_path: Option<String>) -> Result<bool, String> {
    crate::print_windows::print(window, pdf_path.as_deref())
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn print(window: &WebviewWindow, pdf_path: Option<String>) -> Result<bool, String> {
    if pdf_path.is_some() {
        return Err("PDF保存は印刷ダイアログから行ってください".into());
    }
    // 用紙サイズはCSSの@pageに従う
    window.print().map(|()| true).map_err(|e| e.to_string())
}
