//! Jace Social for the desktop: a native app (Rust + egui, drawn on the GPU, no web view) for the
//! Jace Social API at social.jace.company. See README.md.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// egui 0.38 renamed a few things (Ui::id, Id::new, WidgetType); the old names still work.
#![allow(deprecated)]

mod api;
mod calls;
mod capture;
mod media;
mod app;
mod config;
mod desktop;
mod emoji_picker;
mod fonts;
mod images;
mod links;
mod motion;
mod sounds;
mod live;
mod markdown;
mod models;
mod secrets;
mod shots;
mod theme;
mod ui;
mod ui_call;
mod ui_chat;
mod ui_more;
mod ui_pages;
mod ui_settings;
mod ui_server_more;
mod ui_side;
mod update;

use eframe::egui;
use std::time::Instant;

fn main() -> eframe::Result {
    let started = Instant::now();
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("jace-social {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let hidden = args.iter().any(|a| a == "--hidden");
    // an invite link this start was given (Linux, Windows); one app at a time: if one is running,
    // it gets the link (or is just shown) and this start ends
    let link = links::from_args(&args);
    let shots = std::env::var_os("JACE_SHOTS").is_some();
    if !shots && links::hand_to_running(link.as_deref()) {
        return Ok(());
    }
    if let Some(code) = link.as_deref().and_then(links::invite_code) {
        links::deliver(Some(code));
    }
    if !shots {
        if let Some(l) = links::listen() {
            l.serve();
        }
    }
    #[cfg(target_os = "macos")]
    links::mac_listen(Box::new(|url| links::deliver(links::invite_code(&url))));
    // what an update left behind (the old program on Windows, the old bundle on macOS)
    std::thread::spawn(update::clean_up);
    let icon = image::load_from_memory(desktop::ICON_PNG).ok().map(|i| {
        let i = i.thumbnail(128, 128).to_rgba8();
        egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
    });
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(desktop::APP_NAME)
        .with_app_id("jace-social")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([640.0, 420.0]);
    if let Some(i) = icon {
        viewport = viewport.with_icon(i);
    }
    let options = eframe::NativeOptions {
        viewport,
        // no MSAA: egui anti-aliases itself; saves GPU memory
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };
    eframe::run_native(desktop::APP_NAME, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, hidden, started)))))
}
