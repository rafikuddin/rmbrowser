//! A small picture of the page in a tab, for the card shown when the pointer rests on that tab (ui/card.html).
//! The picture is taken while the tab is on the screen, kept in memory only, and handed over as a data: address.
//! Windows and Linux only: on a Mac the card shows the title and the site.

use wry::WebView;

/// How wide the picture is made where it is resized here (the card shows it at about half of this).
#[cfg(target_os = "linux")]
const WIDTH: f64 = 540.0;

#[cfg(target_os = "linux")]
pub fn capture(view: &WebView, done: impl FnOnce(String) + 'static) {
    use gtk::cairo::{Context, Format, ImageSurface};
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
    use wry::WebViewExtUnix;
    view.webview().snapshot(
        SnapshotRegion::Visible,
        SnapshotOptions::NONE,
        None::<&gtk::gio::Cancellable>,
        move |result| {
            let Ok(full) = result.map_err(|_| ()).and_then(|s| ImageSurface::try_from(s).map_err(|_| ())) else { return };
            let (w, h) = (full.width() as f64, full.height() as f64);
            if w < 2.0 || h < 2.0 {
                return;
            }
            let scale = (WIDTH / w).min(1.0);
            let Ok(small) = ImageSurface::create(Format::Rgb24, (w * scale) as i32, (h * scale) as i32) else { return };
            let mut png = Vec::new();
            {
                let Ok(c) = Context::new(&small) else { return };
                c.scale(scale, scale);
                if c.set_source_surface(&full, 0.0, 0.0).is_err() || c.paint().is_err() {
                    return;
                }
            }
            if small.write_to_png(&mut png).is_ok() {
                done(data_uri("image/png", &png));
            }
        },
    );
}

#[cfg(windows)]
pub fn capture(view: &WebView, done: impl FnOnce(String) + 'static) {
    use webview2_com::{
        CapturePreviewCompletedHandler, Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG,
    };
    use windows::Win32::System::Com::STREAM_SEEK_SET;
    use windows::Win32::UI::Shell::SHCreateMemStream;
    use wry::WebViewExtWindows;
    /// A picture larger than this is left out.
    const LIMIT: usize = 3 * 1024 * 1024;

    let core = view.webview();
    let Some(stream) = (unsafe { SHCreateMemStream(None) }) else { return };
    let filled = stream.clone();
    let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
        if result.is_err() || unsafe { filled.Seek(0, STREAM_SEEK_SET, None) }.is_err() {
            return Ok(());
        }
        let mut jpeg = Vec::new();
        let mut part = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            let hr = unsafe { filled.Read(part.as_mut_ptr().cast(), part.len() as u32, Some(&mut read)) };
            if hr.is_err() || read == 0 || jpeg.len() > LIMIT {
                break;
            }
            jpeg.extend_from_slice(&part[..read as usize]);
        }
        if !jpeg.is_empty() && jpeg.len() <= LIMIT {
            done(data_uri("image/jpeg", &jpeg));
        }
        Ok(())
    }));
    let _ = unsafe { core.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &stream, &handler) };
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn capture(_view: &WebView, _done: impl FnOnce(String) + 'static) {}

#[cfg(any(windows, target_os = "linux"))]
fn data_uri(kind: &str, bytes: &[u8]) -> String {
    use base64::Engine;
    format!("data:{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}
