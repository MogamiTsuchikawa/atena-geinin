//! Windowsでのはがき印刷。
//! ブラウザ標準の印刷は、用紙がプリンターの既定（A4等）になり、印刷可能範囲に合わせて縮小もされる。
//! そこで、WebView2ではがきサイズのPDFを作り、用紙を「はがき」にした印刷ダイアログで
//! 選ばれたプリンターへ、GDIで実寸のまま描画する。

use std::{ffi::c_void, mem::size_of, path::PathBuf, sync::mpsc};

use tauri::WebviewWindow;
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{ICoreWebView2_7, ICoreWebView2Environment6},
    PrintToPdfCompletedHandler,
};
use windows::{
    Data::Pdf::{PdfDocument, PdfPage, PdfPageRenderOptions},
    Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat,
        BitmapTransform, ColorManagementMode, ExifOrientationMode,
    },
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
    Win32::{
        Foundation::{GlobalFree, HGLOBAL, HWND},
        Graphics::{
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDCW, DEVMODEW, DIB_RGB_COLORS,
                DM_FORMNAME, DM_IN_BUFFER, DM_ORIENTATION, DM_OUT_BUFFER, DM_PAPERLENGTH,
                DM_PAPERSIZE, DM_PAPERWIDTH, DM_SCALE, DMORIENT_PORTRAIT,
                DMPAPER_JAPANESE_POSTCARD, DeleteDC, GetDeviceCaps, HALFTONE, HDC, LOGPIXELSX,
                LOGPIXELSY, PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH,
                SRCCOPY, SetStretchBltMode, StretchDIBits,
            },
            Printing::{ClosePrinter, DocumentPropertiesW, OpenPrinterW, PRINTER_HANDLE},
        },
        Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage},
        System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        UI::Controls::Dialogs::{
            CommDlgExtendedError, DEVNAMES, PD_HIDEPRINTTOFILE, PD_NOPAGENUMS, PD_NOSELECTION,
            PD_RETURNDEFAULT, PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGW, PrintDlgW,
        },
    },
    core::{HSTRING, Interface, PCWSTR},
};

/// はがきの大きさ[mm]
const WIDTH: f64 = 100.0;
const HEIGHT: f64 = 148.0;
const INCH: f64 = 25.4;
/// 高解像度のプリンターでも、画像がこれより細かくなる必要はない
const MAX_RENDER_DPI: f64 = 600.0;

type Res<T> = Result<T, String>;

fn text(e: windows::core::Error) -> String {
    e.to_string()
}

/// 印刷する。利用者がダイアログでキャンセルしたらfalse
pub fn print(window: &WebviewWindow, pdf_path: Option<&str>) -> Res<bool> {
    if let Some(path) = pdf_path {
        let pdf = webview_pdf(window)?;
        std::fs::write(path, pdf).map_err(|e| format!("PDFを保存できませんでした: {e}"))?;
        return Ok(true);
    }
    // HWNDはスレッドを越えて渡せないので数値で運ぶ
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    // ドライバーの画面がCOMの状態を変えうるので、専用のスレッドで開く
    let chosen = std::thread::spawn(move || choose_printer(owner))
        .join()
        .map_err(|_| "印刷ダイアログを開けませんでした")??;
    let Some((device, mode)) = chosen else {
        return Ok(false);
    };
    let pdf = webview_pdf(window)?;
    print_pdf(&device, &mode, &pdf, None)?;
    Ok(true)
}

// ---- WebView2 → PDF ----

/// 住所を含む一時ファイルを、途中で失敗しても残さない
struct TempFile(PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn webview_pdf(window: &WebviewWindow) -> Res<Vec<u8>> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let file = TempFile(
        std::env::temp_dir().join(format!("atena-geinin-{}-{stamp}.pdf", std::process::id())),
    );
    let path = HSTRING::from(file.0.as_os_str());
    let (tx, rx) = mpsc::channel::<Res<()>>();
    window
        .with_webview(move |pw| {
            let done = tx.clone();
            // SAFETY: with_webviewはメインスレッドで有効なWebView2を渡す
            let started = (|| unsafe {
                let settings = pw
                    .environment()
                    .cast::<ICoreWebView2Environment6>()?
                    .CreatePrintSettings()?;
                settings.SetPageWidth(WIDTH / INCH)?;
                settings.SetPageHeight(HEIGHT / INCH)?;
                settings.SetMarginTop(0.0)?;
                settings.SetMarginBottom(0.0)?;
                settings.SetMarginLeft(0.0)?;
                settings.SetMarginRight(0.0)?;
                settings.SetScaleFactor(1.0)?;
                settings.SetShouldPrintHeaderAndFooter(false)?;
                let handler = PrintToPdfCompletedHandler::create(Box::new(move |result, ok| {
                    let _ = done.send(match result {
                        Ok(()) if ok => Ok(()),
                        Ok(()) => Err("印刷用のPDFを作れませんでした".into()),
                        Err(e) => Err(text(e)),
                    });
                    Ok(())
                }));
                pw.controller()
                    .CoreWebView2()?
                    .cast::<ICoreWebView2_7>()?
                    .PrintToPdf(&path, &settings, &handler)
            })();
            if let Err(e) = started {
                let _ = tx.send(Err(text(e)));
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())??;
    std::fs::read(&file.0).map_err(|e| e.to_string())
}

// ---- プリンターの選択と用紙 ----

/// DEVMODEW。後ろにドライバー独自の設定が続くため、可変長のまま持つ（u64は境界揃えのため）
#[derive(Clone)]
struct Mode(Vec<u64>);

impl Mode {
    fn with_len(bytes: usize) -> Self {
        Mode(vec![0; bytes.max(size_of::<DEVMODEW>()).div_ceil(8)])
    }
    fn ptr(&self) -> *const DEVMODEW {
        self.0.as_ptr().cast()
    }
    fn ptr_mut(&mut self) -> *mut DEVMODEW {
        self.0.as_mut_ptr().cast()
    }
    fn bytes(&self) -> usize {
        self.0.len() * 8
    }
    unsafe fn from_global(h: HGLOBAL) -> Option<Self> {
        unsafe {
            let p = GlobalLock(h);
            if p.is_null() {
                return None;
            }
            let len = GlobalSize(h);
            let mut mode = Mode::with_len(len);
            std::ptr::copy_nonoverlapping(p.cast::<u8>(), mode.ptr_mut().cast(), len);
            let _ = GlobalUnlock(h);
            Some(mode)
        }
    }
    unsafe fn to_global(&self) -> Res<HGLOBAL> {
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE, self.bytes()).map_err(text)?;
            let p = GlobalLock(h);
            if p.is_null() {
                let _ = GlobalFree(Some(h));
                return Err("メモリを確保できませんでした".into());
            }
            std::ptr::copy_nonoverlapping(self.ptr().cast::<u8>(), p.cast(), self.bytes());
            let _ = GlobalUnlock(h);
            Ok(h)
        }
    }
}

unsafe fn device_name(names: HGLOBAL) -> Option<HSTRING> {
    unsafe {
        let p = GlobalLock(names);
        if p.is_null() {
            return None;
        }
        let offset = (*p.cast::<DEVNAMES>()).wDeviceOffset as usize;
        let name = HSTRING::from_wide(PCWSTR(p.cast::<u16>().add(offset)).as_wide());
        let _ = GlobalUnlock(names);
        Some(name)
    }
}

/// 用紙を「はがき・縦・等倍」にし、ドライバーに矛盾を解消させる
fn postcard_mode(device: &HSTRING, mode: &Mode) -> Res<Mode> {
    let mut wanted = mode.clone();
    // SAFETY: wantedはDEVMODEW以上の大きさがあり、outはドライバーが求める大きさで確保する
    unsafe {
        let m = &mut *wanted.ptr_mut();
        m.dmFields |= DM_PAPERSIZE | DM_ORIENTATION | DM_SCALE;
        m.dmFields.0 &= !(DM_PAPERLENGTH | DM_PAPERWIDTH | DM_FORMNAME).0;
        m.Anonymous1.Anonymous1.dmPaperSize = DMPAPER_JAPANESE_POSTCARD as i16;
        m.Anonymous1.Anonymous1.dmOrientation = DMORIENT_PORTRAIT as i16;
        m.Anonymous1.Anonymous1.dmScale = 100;

        let mut printer = PRINTER_HANDLE::default();
        OpenPrinterW(device, &mut printer, None).map_err(text)?;
        let size = DocumentPropertiesW(None, printer, device, None, None, 0);
        let merged = (size > 0).then(|| {
            let mut out = Mode::with_len(size as usize);
            let r = DocumentPropertiesW(
                None,
                printer,
                device,
                Some(out.ptr_mut()),
                Some(wanted.ptr()),
                (DM_IN_BUFFER | DM_OUT_BUFFER).0,
            );
            (r > 0).then_some(out)
        });
        let _ = ClosePrinter(printer);
        merged
            .flatten()
            .ok_or_else(|| "プリンターの用紙を設定できませんでした".into())
    }
}

struct Dc(HDC);
impl Dc {
    fn new(device: &HSTRING, mode: &Mode) -> Res<Self> {
        // SAFETY: modeは有効なDEVMODEW
        let dc = unsafe { CreateDCW(PCWSTR::null(), device, PCWSTR::null(), Some(mode.ptr())) };
        if dc.is_invalid() {
            return Err("プリンターに接続できませんでした".into());
        }
        Ok(Dc(dc))
    }
    fn dpi(&self) -> (f64, f64) {
        // SAFETY: 有効なDC
        unsafe {
            (
                GetDeviceCaps(Some(self.0), LOGPIXELSX) as f64,
                GetDeviceCaps(Some(self.0), LOGPIXELSY) as f64,
            )
        }
    }
    /// 用紙全体の大きさ[mm]
    fn paper(&self) -> (f64, f64) {
        let (x, y) = self.dpi();
        // SAFETY: 有効なDC
        unsafe {
            (
                GetDeviceCaps(Some(self.0), PHYSICALWIDTH) as f64 / x * INCH,
                GetDeviceCaps(Some(self.0), PHYSICALHEIGHT) as f64 / y * INCH,
            )
        }
    }
}
impl Drop for Dc {
    fn drop(&mut self) {
        // SAFETY: 自分で作ったDC
        unsafe {
            let _ = DeleteDC(self.0);
        }
    }
}

/// フチなし等、わずかに大きさの違う「はがき」も認める
fn is_postcard((w, h): (f64, f64)) -> bool {
    (w - WIDTH).abs() < 6.0 && (h - HEIGHT).abs() < 6.0
}

/// 用紙を「はがき」にした印刷ダイアログを開く。キャンセルならNone
fn choose_printer(owner: isize) -> Res<Option<(HSTRING, Mode)>> {
    // SAFETY: PRINTDLGWの各ハンドルは、この関数の中で確保・解放する
    unsafe {
        let mut pd = PRINTDLGW {
            lStructSize: size_of::<PRINTDLGW>() as u32,
            Flags: PD_RETURNDEFAULT,
            ..Default::default()
        };
        // 既定のプリンターがなければ、そのままダイアログに任せる
        if PrintDlgW(&mut pd).as_bool()
            && let (Some(device), Some(mode)) =
                (device_name(pd.hDevNames), Mode::from_global(pd.hDevMode))
            && let Ok(postcard) = postcard_mode(&device, &mode)
        {
            let h = postcard.to_global()?;
            let _ = GlobalFree(Some(pd.hDevMode));
            pd.hDevMode = h;
        }
        pd.hwndOwner = HWND(owner as *mut c_void);
        pd.nCopies = 1;
        pd.Flags =
            PD_NOPAGENUMS | PD_NOSELECTION | PD_HIDEPRINTTOFILE | PD_USEDEVMODECOPIESANDCOLLATE;
        let ok = PrintDlgW(&mut pd).as_bool();
        let error = CommDlgExtendedError().0;
        let chosen = ok
            .then(|| Some((device_name(pd.hDevNames)?, Mode::from_global(pd.hDevMode)?)))
            .flatten();
        for h in [pd.hDevMode, pd.hDevNames] {
            if !h.is_invalid() {
                let _ = GlobalFree(Some(h));
            }
        }
        if !ok {
            return if error == 0 {
                Ok(None)
            } else {
                Err(format!("印刷ダイアログを開けませんでした（{error:#x}）"))
            };
        }
        let (device, mode) = chosen.ok_or("プリンターの設定を読み取れませんでした")?;
        // ダイアログで別のプリンターを選ぶと、用紙がそのプリンターの既定に戻ることがある
        if is_postcard(Dc::new(&device, &mode)?.paper()) {
            return Ok(Some((device, mode)));
        }
        let mode = postcard_mode(&device, &mode)?;
        if !is_postcard(Dc::new(&device, &mode)?.paper()) {
            return Err(format!(
                "「{device}」では用紙「はがき」を使えません。はがきに対応したプリンターを選んでください"
            ));
        }
        Ok(Some((device, mode)))
    }
}

// ---- PDF → プリンター ----

fn open_pdf(pdf: &[u8]) -> windows::core::Result<PdfDocument> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(pdf)?;
    writer.StoreAsync()?.join()?;
    writer.DetachStream()?;
    stream.Seek(0)?;
    PdfDocument::LoadFromStreamAsync(&stream)?.join()
}

/// ページをBGRA（上の行から）の画像にする
fn render(page: &PdfPage, width: u32, height: u32) -> windows::core::Result<Vec<u8>> {
    let options = PdfPageRenderOptions::new()?;
    options.SetDestinationWidth(width)?;
    options.SetDestinationHeight(height)?;
    options.SetIsIgnoringHighContrast(true)?;
    options.SetBitmapEncoderId(BitmapEncoder::BmpEncoderId()?)?;
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?
        .join()?;
    stream.Seek(0)?;
    // Windowsの表示倍率によって描画結果の画素数が増えるため、GDIに渡す寸法に揃える。
    let transform = BitmapTransform::new()?;
    transform.SetScaledWidth(width)?;
    transform.SetScaledHeight(height)?;
    transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let pixels = BitmapDecoder::CreateAsync(&stream)?
        .join()?
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Ignore,
            &transform,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?;
    Ok(pixels.DetachPixelData()?.to_vec())
}

/// 用紙の左上を原点に、実寸で印刷する。outputはテスト用のファイル出力先
fn print_pdf(device: &HSTRING, mode: &Mode, pdf: &[u8], output: Option<&HSTRING>) -> Res<()> {
    let document = open_pdf(pdf).map_err(text)?;
    let dc = Dc::new(device, mode)?;
    let name = HSTRING::from("宛名");
    let info = DOCINFOW {
        cbSize: size_of::<DOCINFOW>() as i32,
        lpszDocName: PCWSTR(name.as_ptr()),
        lpszOutput: output.map_or(PCWSTR::null(), |s| PCWSTR(s.as_ptr())),
        ..Default::default()
    };
    // SAFETY: dcとinfoはEndDoc/AbortDocまで生きている
    unsafe {
        if StartDocW(dc.0, &info) <= 0 {
            return Err("印刷を開始できませんでした".into());
        }
        let result = (|| {
            for i in 0..document.PageCount().map_err(text)? {
                draw_page(&dc, &document.GetPage(i).map_err(text)?)?;
            }
            Ok(())
        })();
        if result.is_err() {
            AbortDoc(dc.0);
        } else if EndDoc(dc.0) <= 0 {
            return Err("印刷を完了できませんでした".into());
        }
        result
    }
}

fn draw_page(dc: &Dc, page: &PdfPage) -> Res<()> {
    let (dpi_x, dpi_y) = dc.dpi();
    let px = |mm: f64, dpi: f64| (mm / INCH * dpi).round() as i32;
    let width = px(WIDTH, dpi_x.min(MAX_RENDER_DPI));
    let height = px(HEIGHT, dpi_y.min(MAX_RENDER_DPI));
    let pixels = render(page, width as u32, height as u32).map_err(text)?;
    if pixels.len() != width as usize * height as usize * 4 {
        return Err("宛名の画像を作れませんでした".into());
    }
    let bitmap = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // 負の値は上の行から並ぶことを表す
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: pixelsの長さは直前に確認した
    unsafe {
        if StartPage(dc.0) <= 0 {
            return Err("ページを印刷できませんでした".into());
        }
        SetStretchBltMode(dc.0, HALFTONE);
        // DCの原点は印刷可能範囲の左上なので、用紙の左上へ戻す
        let drawn = StretchDIBits(
            dc.0,
            -GetDeviceCaps(Some(dc.0), PHYSICALOFFSETX),
            -GetDeviceCaps(Some(dc.0), PHYSICALOFFSETY),
            px(WIDTH, dpi_x),
            px(HEIGHT, dpi_y),
            0,
            0,
            width,
            height,
            Some(pixels.as_ptr().cast()),
            &bitmap,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        if drawn == 0 || EndPage(dc.0) <= 0 {
            return Err("ページを印刷できませんでした".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 各ページの左20mm・上30mmに40×50mmの黒い四角がある、はがき大の2ページPDF
    fn sample_pdf() -> Vec<u8> {
        let pt = |mm: f64| mm / INCH * 72.0;
        let content = format!(
            "{:.3} {:.3} {:.3} {:.3} re f",
            pt(20.0),
            pt(HEIGHT - 30.0 - 50.0),
            pt(40.0),
            pt(50.0)
        );
        let page = format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {:.3} {:.3}]/Contents 4 0 R/Resources<<>>>>",
            pt(WIDTH),
            pt(HEIGHT)
        );
        let objects = [
            "<</Type/Catalog/Pages 2 0 R>>".to_string(),
            "<</Type/Pages/Kids[3 0 R 5 0 R]/Count 2>>".to_string(),
            page.clone(),
            format!("<</Length {}>>stream\n{content}\nendstream", content.len()),
            page,
        ];
        let mut pdf = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf += &format!("{} 0 obj\n{o}\nendobj\n", i + 1);
        }
        let xref = pdf.len();
        pdf += "xref\n0 6\n0000000000 65535 f \n";
        for o in offsets {
            pdf += &format!("{o:010} 00000 n \n");
        }
        pdf += &format!("trailer<</Size 6/Root 1 0 R>>\nstartxref\n{xref}\n%%EOF\n");
        pdf.into_bytes()
    }

    /// ページの黒い部分の [左, 上, 右, 下]（mm）
    fn black_box(page: &PdfPage) -> [f64; 4] {
        const PX: f64 = 10.0; // 1mmあたりの画素数
        // SizeはDIP（1/96インチ）
        let size = page.Size().unwrap();
        let w = (size.Width as f64 / 96.0 * INCH * PX).round() as u32;
        let h = (size.Height as f64 / 96.0 * INCH * PX).round() as u32;
        let pixels = render(page, w, h).unwrap();
        let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
        for (i, p) in pixels.chunks(4).enumerate() {
            if p[0] < 128 {
                let (x, y) = (i as u32 % w, i as u32 / w);
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
            }
        }
        [l, t, r, b].map(|v| v as f64 / PX)
    }

    fn assert_real_size(actual: [f64; 4]) {
        for (a, e) in actual.iter().zip([20.0, 30.0, 60.0, 80.0]) {
            assert!((a - e).abs() < 0.3, "実寸ではありません: {actual:?}");
        }
    }

    #[test]
    fn pdf_is_rendered_at_real_size() {
        let pdf = open_pdf(&sample_pdf()).unwrap();
        assert_real_size(black_box(&pdf.GetPage(0).unwrap()));
    }

    /// 紙を使わず「Microsoft Print to PDF」へ出し、縮小や位置ずれがないことを測る。
    /// このプリンターは「はがき」に対応しないことがあるため、用紙は問わない
    #[test]
    #[ignore = "Microsoft Print to PDF が必要"]
    fn printed_at_real_size() {
        let device = HSTRING::from("Microsoft Print to PDF");
        let default = default_mode(&device);
        let mode = postcard_mode(&device, &default).unwrap_or(default);
        println!("用紙[mm]: {:?}", Dc::new(&device, &mode).unwrap().paper());
        let file =
            TempFile(std::env::temp_dir().join(format!("atena-test-{}.pdf", std::process::id())));
        print_pdf(
            &device,
            &mode,
            &sample_pdf(),
            Some(&HSTRING::from(file.0.as_os_str())),
        )
        .unwrap();
        // スプーラーの書き込みを待つ
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if let Ok(pdf) = std::fs::read(&file.0)
                && let Ok(document) = open_pdf(&pdf)
            {
                assert_eq!(document.PageCount().unwrap(), 2);
                for index in 0..2 {
                    let bounds = black_box(&document.GetPage(index).unwrap());
                    println!("{}ページ目の四角の左・上・右・下[mm]: {bounds:?}", index + 1);
                    assert_real_size(bounds);
                }
                return;
            }
        }
        panic!("PDFが出力されませんでした");
    }

    fn default_mode(device: &HSTRING) -> Mode {
        unsafe {
            let mut printer = PRINTER_HANDLE::default();
            OpenPrinterW(device, &mut printer, None).unwrap();
            let size = DocumentPropertiesW(None, printer, device, None, None, 0);
            let mut out = Mode::with_len(size as usize);
            let r = DocumentPropertiesW(
                None,
                printer,
                device,
                Some(out.ptr_mut()),
                None,
                DM_OUT_BUFFER.0,
            );
            let _ = ClosePrinter(printer);
            assert!(r > 0);
            out
        }
    }
}
