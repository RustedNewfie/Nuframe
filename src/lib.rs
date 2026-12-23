//! Nuframe — CBR/CBZ Comic Optimizer library crate.

pub mod app;
pub mod archive;
pub mod error;
pub mod i18n;
pub mod imaging;
pub mod menu;
pub mod pipeline;
pub mod types;

pub use app::run;
