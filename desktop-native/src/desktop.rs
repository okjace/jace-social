//! The desktop around the window: tray icon with the unread count, native notifications, starting
//! at login, opening links in the browser.

use std::sync::Arc;

pub const APP_NAME: &str = "Jace Social";
pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// What the tray (or a clicked notification) asks the app to do.
#[derive(Debug, Clone)]
pub enum DesktopCmd {
    Show,
    Quit,
    /// a notification was clicked: open this chat ("dm:<uuid>" or "ch:<channel>[@server]")
    Open(String),
}

pub type Sink = Arc<dyn Fn(DesktopCmd) + Send + Sync>;

// ------------------------------------------------------------------------------------- links

pub fn open_url(url: &str) {
    let url = url.to_string();
    // the browser launcher can block for a moment: keep it off the UI thread
    std::thread::spawn(move || {
        if let Err(e) = webbrowser::open(&url) {
            eprintln!("couldn't open the browser: {e}");
        }
    });
}

// ----------------------------------------------------------------------------- notifications

pub fn notify(title: &str, body: &str, open: Option<String>, sink: Sink) {
    let (title, body) = (title.to_string(), body.to_string());
    std::thread::spawn(move || {
        let mut n = notify_rust::Notification::new();
        n.summary(&title).body(&body).appname(APP_NAME);
        #[cfg(target_os = "linux")]
        {
            n.icon("jace-social").action("default", "Open").hint(notify_rust::Hint::DesktopEntry("jace-social".into()));
            if let Ok(h) = n.show() {
                h.wait_for_action(|action| {
                    if action == "default" {
                        if let Some(o) = open {
                            sink(DesktopCmd::Open(o));
                        } else {
                            sink(DesktopCmd::Show);
                        }
                    }
                });
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (open, sink);
            let _ = n.show();
        }
    });
}

// ---------------------------------------------------------------------------- start at login

fn launcher() -> Option<auto_launch::AutoLaunch> {
    // inside an AppImage, start the AppImage itself (the exe is in a temporary mount)
    let path = std::env::var("APPIMAGE").ok().filter(|p| !p.is_empty()).or_else(|| {
        let exe = std::env::current_exe().ok()?;
        #[cfg(target_os = "macos")]
        {
            // .../Jace Social.app/Contents/MacOS/jace-social -> the .app
            if let Some(app) = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")) {
                return Some(app.to_string_lossy().into_owned());
            }
        }
        Some(exe.to_string_lossy().into_owned())
    })?;
    auto_launch::AutoLaunchBuilder::new().set_app_name(APP_NAME).set_app_path(&path).set_args(&["--hidden"]).build().ok()
}

pub fn start_at_login() -> bool {
    launcher().and_then(|l| l.is_enabled().ok()).unwrap_or(false)
}

pub fn set_start_at_login(on: bool) -> Result<(), String> {
    let l = launcher().ok_or("Not supported here")?;
    if on { l.enable() } else { l.disable() }.map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------------- the icon

/// The app icon at `size` px, RGBA, with a red badge holding the unread count when there is one.
pub fn badge_icon(size: u32, unread: u32) -> Vec<u8> {
    let base = image::load_from_memory(ICON_PNG).map(|i| i.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(size, size));
    let mut img = image::imageops::resize(&base, size, size, image::imageops::FilterType::Triangle);
    if unread > 0 {
        let s = size as f32;
        let r = s * 0.30;
        let (cx, cy) = (s - r - 0.5, s - r - 0.5);
        for y in 0..size {
            for x in 0..size {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let cover = (r + 0.5 - d).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let p = img.get_pixel_mut(x, y);
                    let red = [0xe0u8, 0x40, 0x40];
                    for c in 0..3 {
                        p[c] = (p[c] as f32 * (1.0 - cover) + red[c] as f32 * cover) as u8;
                    }
                    p[3] = p[3].max((cover * 255.0) as u8);
                }
            }
        }
        // the count in a tiny 3x5 pixel font
        let text = if unread > 9 { "9+".to_string() } else { unread.to_string() };
        let scale = ((r * 1.1) / 5.0).floor().max(1.0) as u32;
        let w = text.len() as u32 * 4 * scale - scale;
        let (x0, y0) = ((cx - w as f32 / 2.0).round() as i64, (cy - 2.5 * scale as f32).round() as i64);
        for (i, ch) in text.chars().enumerate() {
            let glyph = glyph(ch);
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..3 {
                    if bits & (0b100 >> col) != 0 {
                        for dy in 0..scale {
                            for dx in 0..scale {
                                let x = x0 + ((i as u32 * 4 + col) * scale + dx) as i64;
                                let y = y0 + (row as u32 * scale + dy) as i64;
                                if x >= 0 && y >= 0 && (x as u32) < size && (y as u32) < size {
                                    img.put_pixel(x as u32, y as u32, image::Rgba([255, 255, 255, 255]));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    img.into_raw()
}

fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        _ => [0; 5],
    }
}

// ---------------------------------------------------------------------------------- the tray

pub use tray::Tray;

#[cfg(target_os = "linux")]
mod tray {
    //! Linux: StatusNotifierItem over D-Bus (KDE, GNOME with AppIndicator, waybar, labwc panels...),
    //! pure Rust, no GTK.
    use super::*;
    use ksni::blocking::TrayMethods;

    struct Sni {
        unread: u32,
        sink: Sink,
    }

    impl ksni::Tray for Sni {
        fn id(&self) -> String {
            "jace-social".into()
        }
        fn title(&self) -> String {
            label(self.unread)
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            [32u32, 64]
                .into_iter()
                .map(|s| {
                    let mut data = badge_icon(s, self.unread);
                    for px in data.chunks_exact_mut(4) {
                        px.rotate_right(1); // RGBA -> ARGB
                    }
                    ksni::Icon { width: s as i32, height: s as i32, data }
                })
                .collect()
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip { title: label(self.unread), ..Default::default() }
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            (self.sink)(DesktopCmd::Show);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            vec![
                StandardItem { label: "Open Jace Social".into(), activate: Box::new(|t: &mut Self| (t.sink)(DesktopCmd::Show)), ..Default::default() }.into(),
                ksni::MenuItem::Separator,
                StandardItem { label: "Quit".into(), activate: Box::new(|t: &mut Self| (t.sink)(DesktopCmd::Quit)), ..Default::default() }.into(),
            ]
        }
    }

    pub struct Tray {
        handle: ksni::blocking::Handle<Sni>,
        unread: u32,
    }

    impl Tray {
        pub fn new(sink: Sink) -> Option<Tray> {
            match (Sni { unread: 0, sink }).spawn() {
                Ok(handle) => Some(Tray { handle, unread: 0 }),
                Err(e) => {
                    eprintln!("no tray: {e}");
                    None
                }
            }
        }
        pub fn set_unread(&mut self, n: u32) {
            if n != self.unread {
                self.unread = n;
                self.handle.update(|t| t.unread = n);
            }
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
mod tray {
    //! Windows and macOS: the system tray / menu bar extra (tray-icon). Created on the UI thread
    //! once the event loop runs.
    use super::*;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Tray {
        icon: TrayIcon,
        unread: u32,
    }

    fn icon(unread: u32) -> Option<Icon> {
        Icon::from_rgba(badge_icon(32, unread), 32, 32).ok()
    }

    impl Tray {
        pub fn new(sink: Sink) -> Option<Tray> {
            let open = MenuItem::new("Open Jace Social", true, None);
            let quit = MenuItem::new("Quit", true, None);
            let menu = Menu::new();
            menu.append(&open).ok()?;
            menu.append(&quit).ok()?;
            let (open_id, quit_id) = (open.id().clone(), quit.id().clone());
            let s = sink.clone();
            let _ = MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                if e.id == open_id {
                    s(DesktopCmd::Show);
                } else if e.id == quit_id {
                    s(DesktopCmd::Quit);
                }
            })));
            let s = sink.clone();
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if let TrayIconEvent::DoubleClick { .. } = e {
                    s(DesktopCmd::Show);
                }
            }));
            let icon = TrayIconBuilder::new().with_menu(Box::new(menu)).with_tooltip(APP_NAME).with_icon(icon(0)?).build().ok()?;
            Some(Tray { icon, unread: 0 })
        }
        pub fn set_unread(&mut self, n: u32) {
            if n != self.unread {
                self.unread = n;
                let _ = self.icon.set_icon(icon(n));
                let _ = self.icon.set_tooltip(Some(label(n)));
            }
        }
    }
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
mod tray {
    use super::*;
    pub struct Tray;
    impl Tray {
        pub fn new(_sink: Sink) -> Option<Tray> {
            None
        }
        pub fn set_unread(&mut self, _n: u32) {}
    }
}

fn label(unread: u32) -> String {
    match unread {
        0 => APP_NAME.to_string(),
        1 => format!("{APP_NAME} - 1 unread"),
        n => format!("{APP_NAME} - {n} unread"),
    }
}
