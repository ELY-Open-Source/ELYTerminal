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
pub mod term;
#[cfg(test)]
mod testlog;
#[cfg(all(test, target_os = "linux"))]
mod testx11;
pub mod themes;
pub mod updates;
pub mod workspace;
#[cfg(test)]
mod seeded {
    #[test]
    fn seeded_fails() {
        assert_eq!(std::hint::black_box(1) + 1, 3);
    }
}
