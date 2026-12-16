//! Bek apps on the Linux desktop, the web apart: what shows an app's page
//! in a GTK 4 window, its mouse, keys and text fields handed to the core,
//! and what an app asks of the desktop — its clipboard, its file pickers,
//! its songs and videos — done; and a whole window of one app, apart from
//! any browser's. The browser's window (`crates/linux`) shows the apps of
//! its tabs with it, and the store (`crates/bek-store`) is made of it.

pub mod app_window;
pub mod copying;
mod field_menu;
pub mod keys;
pub mod media;
pub mod page;
pub mod picker;
pub mod program;
pub mod shots;
pub mod surface;
pub mod text;
pub mod theme;

pub use theme::Theme;
