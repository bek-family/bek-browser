//! The browser apart from any window: its tabs, its bar and popups drawn
//! by Bek's own engine as the phone draws its apps, where an address
//! leads, what each key and click does, what pages ask and download. A
//! platform's window (`crates/linux`) shows what this crate draws, hands
//! it what a person does and what its pages say, and carries out what it
//! is told.

pub mod address;
pub mod app_window;
pub mod apps;
pub mod blocking;
pub mod bookmarks;
pub mod chrome;
pub mod desktop;
pub mod downloads;
pub mod error_page;
pub mod field;
pub mod field_view;
pub mod history;
pub mod input;
pub mod keys;
pub mod language;
pub mod popup;
pub mod profile;
pub mod prompts;
pub mod session;
pub mod settings;
pub mod settings_page;
pub mod start;
pub mod store;
pub mod store_window;
pub mod suggest;
pub mod tabs;
pub mod updates;
pub mod view;
pub mod window;
pub mod window_buttons;

pub use chrome::Chrome;
pub use page::Change;
pub use window::{Effect, Event, News, Outcome, Way, Window};
