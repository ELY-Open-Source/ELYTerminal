pub mod app;
pub mod blur;
pub mod control;
#[cfg(windows)]
pub mod defterm;
#[cfg(windows)]
pub mod explorer;
pub mod files;
pub mod git;
pub mod i18n;
pub mod interface;
pub mod keymap;
pub mod menus;
pub mod pet;
pub mod profiles;
#[cfg(windows)]
pub mod registry;
pub mod sessions;
pub mod settings;
pub mod stored;
pub mod term;
#[cfg(test)]
mod testlog;
#[cfg(all(test, target_os = "linux"))]
mod testx11;
#[allow(clippy::disallowed_methods, reason = "theme colors are set here")]
pub mod themes;
pub mod updates;
pub mod workspace;
