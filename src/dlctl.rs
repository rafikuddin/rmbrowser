//! Pause, Resume and Cancel for running downloads.
//!
//! Only the Windows web view (WebView2) offers this. `wry` does not hand out the download, so this adds its own
//! handler next to `wry`'s and keeps what WebView2 calls the download operation. That handler also says when the
//! download has ended: `wry`'s own "completed" call is not used on Windows, because WebView2 reports a paused
//! download as interrupted and `wry` would call that a failure. On other systems nothing happens here, no download
//! gets a number and the Downloads page shows no such buttons.
//!
//! "Ask where to save" is done here too on Windows: the download is put on hold (a WebView2 deferral) while the Save
//! As window is open on another thread, so the browser keeps working. Waiting inside the handler froze the whole app.

#[cfg(windows)]
pub use windows::{answer, cancel, pause, resume, watch};

#[cfg(not(windows))]
pub use other::{answer, cancel, pause, resume, watch};

#[cfg(not(windows))]
mod other {
    use crate::UserEvent;
    use tao::event_loop::EventLoopProxy;
    use wry::WebView;

    pub fn watch(_view: &WebView, _tab: u32, _ask: impl Fn() -> bool + 'static, _proxy: EventLoopProxy<UserEvent>) {}
    pub fn answer(_op: u64, _path: Option<&str>) -> bool {
        false
    }
    pub fn pause(_op: u64) -> bool {
        false
    }
    pub fn resume(_op: u64) -> bool {
        false
    }
    pub fn cancel(_op: u64) -> Option<u32> {
        None
    }
}

#[cfg(windows)]
mod windows {
    use crate::UserEvent;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::rc::Rc;
    use tao::event_loop::EventLoopProxy;
    use webview2_com::{
        take_pwstr, DownloadStartingEventHandler, Microsoft::Web::WebView2::Win32::*, StateChangedEventHandler,
    };
    use windows_core::{Interface, BOOL, HSTRING, PWSTR};
    use wry::{WebView, WebViewExtWindows};

    struct Running {
        operation: ICoreWebView2DownloadOperation,
        tab: u32,
        paused: Cell<bool>,
    }

    /// A download that waits for the person to say where it goes.
    struct Held {
        args: ICoreWebView2DownloadStartingEventArgs,
        hold: ICoreWebView2Deferral,
    }

    thread_local! {
        // WebView2 is used from the window's thread only.
        static HELD: RefCell<HashMap<u64, Held>> = RefCell::new(HashMap::new());
        static RUNNING: RefCell<HashMap<u64, Rc<Running>>> = RefCell::new(HashMap::new());
        static LAST: Cell<u64> = const { Cell::new(0) };
    }

    fn get(op: u64) -> Option<Rc<Running>> {
        RUNNING.with(|r| r.borrow().get(&op).cloned())
    }

    fn take(op: u64) -> Option<Rc<Running>> {
        RUNNING.with(|r| r.borrow_mut().remove(&op))
    }

    /// Follows the downloads of one web view. Called after `wry` has added its handler, so that this one runs
    /// second and sees where the file goes.
    pub fn watch(view: &WebView, tab: u32, ask: impl Fn() -> bool + 'static, proxy: EventLoopProxy<UserEvent>) {
        let Ok(core) = view.webview().cast::<ICoreWebView2_4>() else { return };
        let handler = DownloadStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            unsafe {
                let mut cancelled = BOOL::default();
                args.Cancel(&mut cancelled)?;
                if cancelled.as_bool() {
                    return Ok(());
                }
                let operation = args.DownloadOperation()?;
                let mut text = PWSTR::null();
                args.ResultFilePath(&mut text)?;
                let path = take_pwstr(text);
                let op = LAST.with(|n| {
                    n.set(n.get() + 1);
                    n.get()
                });

                let done = proxy.clone();
                let changed = StateChangedEventHandler::create(Box::new(move |operation, _| {
                    let Some(operation) = operation else { return Ok(()) };
                    let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
                    operation.State(&mut state)?;
                    if state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                        return Ok(());
                    }
                    let Some(running) = get(op) else { return Ok(()) };
                    // "interrupted" is also what a pause looks like
                    if state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED && running.paused.get() {
                        return Ok(());
                    }
                    take(op);
                    let ok = state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED;
                    let _ = done.send_event(UserEvent::DownloadDone(running.tab, Some(op), None, ok));
                    Ok(())
                }));
                let mut token = 0i64;
                operation.add_StateChanged(&changed, &mut token)?;

                let running = Rc::new(Running { operation, tab, paused: Cell::new(false) });
                RUNNING.with(|r| r.borrow_mut().insert(op, running));
                if ask() {
                    let held = Held { args: args.clone(), hold: args.GetDeferral()? };
                    HELD.with(|h| h.borrow_mut().insert(op, held));
                    let _ = proxy.send_event(UserEvent::SaveAsk(op, tab));
                    let answered = proxy.clone();
                    std::thread::spawn(move || {
                        let file = std::path::PathBuf::from(&path);
                        let folder = file.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
                        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("download");
                        let chosen = match crate::dialogs::pick_save(&folder, name) {
                            Ok(Some(chosen)) => Some(chosen.to_string_lossy().to_string()),
                            Ok(None) => None,
                            // No window could be shown: save in the folder instead of losing the download.
                            Err(_) => Some(path.clone()),
                        };
                        let _ = answered.send_event(UserEvent::SaveAnswer(op, tab, chosen));
                    });
                } else {
                    let _ = proxy.send_event(UserEvent::DownloadControl(op, path));
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = core.add_DownloadStarting(&handler, &mut token);
        }
    }

    /// Lets a held download go to `path`, or gives it up (None). False: it could not be started.
    pub fn answer(op: u64, path: Option<&str>) -> bool {
        let Some(held) = HELD.with(|h| h.borrow_mut().remove(&op)) else { return false };
        let set = unsafe {
            match path {
                Some(path) => held.args.SetResultFilePath(&HSTRING::from(path)),
                None => {
                    take(op);
                    held.args.SetCancel(true)
                }
            }
        };
        let done = unsafe { held.hold.Complete() };
        set.is_ok() && done.is_ok()
    }

    pub fn pause(op: u64) -> bool {
        let Some(running) = get(op) else { return false };
        // set first: WebView2 may report the change before the call returns
        running.paused.set(true);
        let ok = unsafe { running.operation.Pause() }.is_ok();
        if !ok {
            running.paused.set(false);
        }
        ok
    }

    pub fn resume(op: u64) -> bool {
        let Some(running) = get(op) else { return false };
        running.paused.set(false);
        let ok = unsafe { running.operation.Resume() }.is_ok();
        if !ok {
            running.paused.set(true);
        }
        ok
    }

    /// Stops a download for good and forgets it. Gives the tab it came from.
    pub fn cancel(op: u64) -> Option<u32> {
        let running = take(op)?;
        let _ = unsafe { running.operation.Cancel() };
        Some(running.tab)
    }
}
