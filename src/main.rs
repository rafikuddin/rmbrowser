//! RM Browser: one native window, one web view per tab, plus two UI web views
//! (the tab and address bar, and the menu). Pages the browser draws itself
//! (new tab, settings, history, backup) are served from app:// and talk to Rust over IPC.

#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod adblock;
mod ask;
mod browser;
mod cloud;
mod defaultbrowser;
mod devside;
mod dialogs;
mod dlctl;
mod favicon;
mod files;
mod hls;
mod launch;
mod netblock;
mod oauth;
mod pagetools;
mod passwords;
mod pdffile;
mod permissions;
mod secrets;
mod sites;
mod state;
mod suggest;
mod textutil;
mod thumb;
mod token_store;
mod translate;
mod update;
mod vault;
mod vault_key;
mod video;
mod videolink;

use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Icon, WindowBuilder},
};

/// Everything that reaches the main thread from web views and worker threads.
pub enum UserEvent {
    Ipc {
        from: browser::Source,
        msg: String,
    },
    Url(u32, String),
    /// A tab started (true) or finished loading a page.
    Loading(u32, bool),
    Title(u32, String),
    /// A page asked for a new tab (a target=_blank link or window.open): the tab it came from and the address.
    OpenTab(u32, String),
    /// A tab has a page to show (its content has started to arrive).
    Shown(u32),
    /// The page of a tab called window.close().
    PageClose(u32),
    /// The PDF editor of this tab asks to open a file or to save one.
    PdfPage(u32, String),
    /// The window for choosing a PDF was closed: the tab and the file (Err: no window could be shown).
    PdfChosen(u32, Result<Option<std::path::PathBuf>, String>),
    /// Saving a PDF back to its file ended: the tab and "ok", "changed" or "failed".
    PdfSaved(u32, &'static str),
    /// The sign-in page of the backup account: opens in a tab that closes itself when the sign-in is over.
    SignInTab(String),
    /// A download started: the tab it came from, the file name and the folder it goes to.
    Download(u32, String, String),
    /// The person closed the "Save As" window: that download of the tab does not happen.
    DownloadCancelled(u32),
    /// Windows: the download that was just started can be paused by this number; the path its file goes to.
    #[cfg_attr(not(windows), allow(dead_code))]
    DownloadControl(u64, String),
    /// Windows: a download (its number, its tab) waits while the "Save As" window is open.
    #[cfg_attr(not(windows), allow(dead_code))]
    SaveAsk(u64, u32),
    /// The "Save As" window was answered: the download's number, its tab and the chosen path (None: closed).
    #[cfg_attr(not(windows), allow(dead_code))]
    SaveAnswer(u64, u32, Option<String>),
    /// A download ended: its tab, its number (Windows), the path of the file (if the web view says) and whether
    /// the whole file was saved.
    DownloadDone(u32, Option<u64>, Option<String>, bool),
    /// The Download button on a video was pressed: the tab, the address of the page and what it asks for.
    WebVideo(u32, String, String),
    /// What the page answered for the Ask Claude panel.
    AskText(ask::Kind, String),
    /// Selected text was right-clicked: tab, the page's address, where (rmsel:x,y).
    SelectMenu(u32, String, String),
    /// What the page answered when asked for that selection.
    Selection(u32, String),
    /// A page names its logo: tab, the page's address, rmico:[addresses].
    Icon(u32, String, String),
    /// The logo was fetched: tab, what was asked for, the picture as a data: address (empty if there is none).
    IconReady(u32, String, String),
    /// The source of a tab's page: tab, to be saved as a file (or shown), the answer of the script.
    Source(u32, bool, String),
    /// Time to take a picture of the page in this tab.
    Snap(u32),
    /// The picture: tab, the site it was taken on, the picture as a data: address.
    Thumb(u32, String, String),
    /// How the download of such a video goes.
    Video(video::Note),
    /// An ad tried to take this tab somewhere and was stopped.
    PopupBlocked(u32),
    /// A web page wrote about a login or an address: the tab, the address of the page that sent it and the message.
    WebPw(u32, String, String),
    /// A web page told which language it is in: the tab, the address of the page that sent it and the message.
    WebTr(u32, String, String),
    CloseMenu,
    /// Linux: the person answered a website's question and asked to have it remembered: site, what, allowed.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    SiteAnswer(String, Vec<usize>, bool),
    /// A site asks to show notifications: the question's number, the tab (None: the Ask Claude panel) and the site.
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    NotificationAsk(u64, Option<u32>, String),
    /// The search engine's suggestions for the text typed in the address bar: the number of that change, the text and the answers.
    Suggest(u64, String, Vec<String>),
    /// Ctrl+Tab (false) or Ctrl+Shift+Tab (true) pressed in the page of this tab.
    TabKey(u32, bool),
    /// Ctrl+T, Ctrl+W and the like pressed in the page of this tab (the message, with its secret).
    TabCommand(u32, String),
    /// How many ads and trackers the add-ons have blocked on the page of this tab.
    Blocked(u32, u32),
    Cloud(browser::CloudMsg),
    Update(update::Msg),
    /// Once a minute: time to look for updates, or to finish one while the user is away.
    Tick,
}

fn main() {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // 128 x 128 RGBA pixels of the RM shield (assets/icon-128.rgba).
    let icon = Icon::from_rgba(include_bytes!("../assets/icon-128.rgba").to_vec(), 128, 128).ok();

    // On Windows the system title bar is hidden: the tabs go to the very top and the browser draws its own
    // minimize, maximize and close buttons. Settings, Appearance can bring the system title bar back.
    let frameless = cfg!(target_os = "windows") && !state::system_titlebar_pref();

    let builder = WindowBuilder::new()
        .with_title("RM Browser")
        .with_window_icon(icon)
        .with_decorations(!frameless)
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(LogicalSize::new(480.0, 360.0));
    // a soft shadow round the window, which a window without a title bar would not otherwise have
    #[cfg(target_os = "windows")]
    let builder = {
        use tao::platform::windows::WindowBuilderExtWindows;
        builder.with_undecorated_shadow(true)
    };
    let window = builder.build(&event_loop).expect("could not create the window");

    let mut app = browser::Browser::new(window, proxy);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                app.shutdown();
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent { event: WindowEvent::Resized(_), .. }
            | Event::WindowEvent { event: WindowEvent::ScaleFactorChanged { .. }, .. } => {
                app.touch();
                app.on_resized();
            }
            Event::WindowEvent { event: WindowEvent::Focused(focused), .. } => app.focus_changed(focused),
            // macOS hands over a file opened with RM Browser this way, not as an argument
            Event::Opened { urls } => app.open_files(urls.iter().map(|u| u.to_string())),
            Event::UserEvent(ev) => {
                app.on_event(ev);
                if app.quit_requested() {
                    app.shutdown();
                    *control_flow = ControlFlow::Exit;
                }
            }
            _ => {}
        }
    });
}
