//! DiskWiz core library and optional GTK4/libadwaita frontend (`gui` feature).

pub mod cleaners;
pub mod i18n;
pub mod platform;
pub mod scan;
pub mod treemap;
pub mod util;

#[cfg(feature = "gui")]
pub mod gui;

/// Reverse-DNS application id (desktop file, D-Bus name, GTK application id).
pub const APP_ID: &str = "io.github.violetes631.Diskwiz";
pub const APP_NAME: &str = "DiskWiz";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
