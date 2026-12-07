//! RM Browser: one native window, one web view per tab, plus two UI web views
//! (the tab and address bar, and the menu). Pages the browser draws itself
//! (new tab, settings, history, backup) are served from app:// and talk to Rust over IPC.

#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod browser;
mod cloud;
mod oauth;
mod state;
mod update;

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
    Title(u32, String),
    OpenTab(String),
    Download(String),
    CloseMenu,
    /// Ctrl+Tab (false) or Ctrl+Shift+Tab (true) pressed in the page of this tab.
    TabKey(u32, bool),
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

    let window = WindowBuilder::new()
        .with_title("RM Browser")
        .with_window_icon(icon)
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(LogicalSize::new(480.0, 360.0))
        .build(&event_loop)
        .expect("could not create the window");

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
                app.layout();
            }
            Event::WindowEvent { event: WindowEvent::Focused(focused), .. } => app.focus_changed(focused),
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
