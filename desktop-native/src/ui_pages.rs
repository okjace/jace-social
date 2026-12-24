//! The website's other pages, in the main panel: Discover (servers, bots, apps, themes), Find
//! people, Reports and Appeals (Jace staff), Poly+ and Broadcast.

use crate::app::{App, Page};
use eframe::egui::{self, Rect};

impl App {
    /// Show a page (the sidebar stays on your chats).
    pub fn go_page(&mut self, p: Page) {
        self.view = crate::app::View::Home;
        self.open = None;
        self.forum = None;
        self.page = Some(p);
    }

    pub fn page_view(&mut self, _ui: &mut egui::Ui, _rect: Rect, _p: Page) {}
}
