//! The browser apart from any window: its tabs, its bar and popups drawn
//! by Bek's own engine as the phone draws its apps, where an address
//! leads, what each key and click does, what pages ask and download. A
//! platform's window (`crates/linux`) shows what this crate draws, hands
//! it what a person does and what its pages say, and carries out what it
//! is told.

pub mod address;
pub mod apps;
pub mod chrome;
pub mod downloads;
pub mod error_page;
pub mod field;
pub mod field_view;
pub mod input;
pub mod keys;
pub mod popup;
pub mod prompts;
pub mod start;
pub mod store;
pub mod tabs;
pub mod view;
pub mod window;
pub mod window_buttons;

pub use chrome::Chrome;
pub use window::{Effect, Event, News, Outcome, Way, Window};
