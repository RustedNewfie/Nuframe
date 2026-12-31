//! Nuframe — Comic Optimizer library crate.

pub mod app;
pub mod archive;
pub mod archive_listing;
pub mod error;
pub mod i18n;
pub mod imaging;
#[cfg(target_os = "macos")]
pub mod macos_open;
pub mod menu;
pub mod pipeline;
pub mod types;

pub use app::run;
