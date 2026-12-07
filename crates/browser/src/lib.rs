//! The browser apart from any window: its bar, drawn by Bek's own engine
//! as the phone draws its apps. A platform's window (`crates/linux`) shows
//! what this crate draws and hands it what a person does.

pub mod address;
pub mod chrome;

pub use chrome::Chrome;
