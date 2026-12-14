mod color;
mod mask;
mod picture;
mod profiles;
mod snippets;
mod store;
pub mod window;

use std::{
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::themes;

pub use color::color;
pub use mask::Mask;
pub use picture::{PictureAxis, PictureLength, PicturePosition, PictureRepeat, PictureSize};
pub use profiles::{Profile, command_line, words};
pub use snippets::Snippet;
pub use store::{SettingsStore, load, save};

/// Where new sessions start: home, the shown folder, `start_folder`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartIn {
    #[default]
    Home,
    Session,
    Folder,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorStyle {
    #[default]
    Block,
    Bar,
    Underline,
    Hollow,
}

/// Which Option keys type Alt on macOS.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionAsAlt {
    #[default]
    Off,
    Left,
    Right,
    Both,
}

/// What blurs behind a see-through window on Windows 11.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backdrop {
    #[default]
    Acrylic,
    Mica,
    MicaAlt,
}

/// How glyphs antialias: grayscale, as Windows Terminal draws, or by subpixel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Antialias {
    #[default]
    Grayscale,
    Subpixel,
}

/// The interface's language, by the tag Ely's `I18n` names it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en-US")]
    English,
    #[serde(rename = "zh-CN")]
    SimplifiedChinese,
}

impl Language {
    pub fn tag(self) -> &'static str {
        match self {
            Self::English => "en-US",
            Self::SimplifiedChinese => "zh-CN",
        }
    }
}

/// What the right panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelTab {
    #[default]
    Git,
    Files,
}

/// Where the background picture paints: the terminal's column or the whole window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundScope {
    #[default]
    Terminal,
    Window,
}

/// Everything the settings window edits. A field the file leaves out takes its default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub language: Language,
    /// The interface's family; empty for the system's.
    pub interface_font: String,
    /// The interface's base text, in pixels.
    pub interface_size: u8,
    /// A program path; empty runs the login shell.
    pub shell: String,
    pub start_in: StartIn,
    /// Start in's Folder; empty until one is chosen.
    pub start_folder: String,
    /// What the new-session menu offers before the detected shells.
    pub profiles: Vec<Profile>,
    /// The keys the user chose, by command; a command left out keeps its own.
    pub shortcuts: crate::keymap::Shortcuts,
    /// The commands whose buttons stand at the sessions column's foot, by name.
    pub pinned: Vec<String>,
    /// Texts whose buttons follow the pinned commands.
    pub snippets: Vec<Snippet>,
    pub theme: String,
    /// The theme while the system is dark; none keeps `theme`.
    pub dark_theme: Option<String>,
    /// Themes the user made, each from Ely Dark.
    pub custom_themes: Vec<themes::CustomTheme>,
    /// A picture under the terminal; empty for none.
    pub background_image: String,
    /// Where the picture paints: the terminal's column or the whole window.
    pub background_scope: BackgroundScope,
    /// How the picture fills its box, as CSS's `background-size`.
    pub background_size: PictureSize,
    /// Where the picture sits in its box, as CSS's `background-position`.
    pub background_position: PicturePosition,
    /// Whether the picture tiles to fill its box.
    pub background_repeat: PictureRepeat,
    /// Whether a gradient paints over the picture.
    pub background_gradient: bool,
    /// The gradient's angle in degrees, 0 up and turning clockwise.
    pub background_gradient_angle: f32,
    /// The gradient's first color.
    pub background_gradient_from: String,
    /// The gradient's last color.
    pub background_gradient_to: String,
    /// How opaque the picture is, 0 to 1.
    pub background_image_opacity: f32,
    /// Whether a mask fades the picture, as CSS's `mask-image` does.
    pub background_mask: bool,
    /// The mask's angle in degrees, 0 up and turning clockwise.
    pub background_mask_angle: f32,
    /// The mask's size in the picture's box, as CSS's `mask-size`.
    pub background_mask_size: PictureSize,
    /// Where the mask sits in the picture's box, as CSS's `mask-position`.
    pub background_mask_position: PicturePosition,
    /// The mask's stops: two to sixteen colors, comma separated.
    pub background_mask_stops: String,
    pub font_family: String,
    /// Families tried in order for a character Font family lacks.
    pub font_fallbacks: Vec<String>,
    /// Draws CJK characters; empty leaves them to the family.
    pub cjk_font: String,
    pub font_size: f32,
    /// Normal text's weight; bold sits 300 above it.
    pub font_weight: f32,
    pub line_height: f32,
    /// Subpixel draws only on an opaque window, and never on macOS.
    pub text_antialias: Antialias,
    pub ligatures: bool,
    pub cursor_style: CursorStyle,
    pub cursor_blink: bool,
    /// The cursor glides to its new cell.
    pub cursor_smooth: bool,
    pub background_opacity: f32,
    pub background_blur: bool,
    /// Windows 11's backdrop while blurred.
    pub backdrop: Backdrop,
    pub padding_x: f32,
    pub padding_y: f32,
    /// Whether edge cells' grounds carry past whole cells.
    pub extend_padding_background: bool,
    pub scrollback: u32,
    pub option_as_alt: OptionAsAlt,
    /// Option and Command edit text by word and line, as macOS's text does.
    pub natural_text_editing: bool,
    pub copy_on_select: bool,
    /// A right press copies a selection, else pastes, as Windows Terminal does.
    pub right_click_paste: bool,
    /// A paste a shell would run at once asks first.
    pub paste_protection: bool,
    /// Closing a window or quitting asks first while a session runs a program.
    pub confirm_quit: bool,
    /// The next start opens the sessions this one left.
    pub restore_sessions: bool,
    /// Ely peeks over the main window's top edge.
    pub ely: bool,
    /// How far in from the pane's left edge she stands, in points, as a drag left her.
    pub ely_left: f32,
    /// Ely shows only her hair and ahoge until the pointer comes over her.
    pub ely_low: bool,
    /// A check for a newer release at start and once a day.
    pub check_updates: bool,
    /// Whether `elyterminal ctl` may read and type into sessions.
    pub control: bool,
    pub show_sessions: bool,
    /// 0.2.8's switches, in their old places, read as 0.2.8 read them so its file loads; `store::load` drops them.
    #[serde(
        rename = "drag_sessions",
        skip_serializing,
        deserialize_with = "dropped"
    )]
    pub(crate) dropped_drag_sessions: Option<bool>,
    #[serde(
        rename = "session_menu",
        skip_serializing,
        deserialize_with = "dropped"
    )]
    pub(crate) dropped_session_menu: Option<bool>,
    /// A middle press on a session's row closes it.
    pub middle_close: bool,
    /// A strip at the left shows each session's status mark while the sessions column is hidden.
    pub session_strip: bool,
    #[serde(rename = "files_menu", skip_serializing, deserialize_with = "dropped")]
    pub(crate) dropped_files_menu: Option<bool>,
    pub show_panel: bool,
    pub panel: PanelTab,
    /// The sessions and right columns' widths, in pixels, as their borders were dragged.
    pub sessions_width: f32,
    pub panel_width: f32,
    /// The main window's size, unmaximized, in pixels.
    pub window_width: f32,
    pub window_height: f32,
    /// The shown pane's columns and rows the main window opens at; 0 for none.
    pub window_columns: u16,
    pub window_rows: u16,
    /// Where the main window was left.
    pub window_place: Option<Place>,
    /// The main window was left maximized; written only when so, so a file left unmaximized reads in 0.2.9.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub window_maximized: bool,
}

/// A display's gpui uuid, and the window's top-left from its origin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub display: String,
    pub x: f32,
    pub y: f32,
}

/// A dropped switch reads as a bool, as 0.2.8 read it.
fn dropped<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<Option<bool>, D::Error> {
    bool::deserialize(reader).map(Some)
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::English,
            interface_font: String::new(),
            interface_size: 13,
            shell: String::new(),
            start_in: StartIn::Home,
            start_folder: String::new(),
            profiles: Vec::new(),
            shortcuts: crate::keymap::Shortcuts::new(),
            pinned: Vec::new(),
            snippets: Vec::new(),
            theme: themes::default_id().into(),
            dark_theme: None,
            custom_themes: Vec::new(),
            background_image: String::new(),
            background_scope: BackgroundScope::Terminal,
            background_size: PictureSize::Cover,
            background_position: PicturePosition::default(),
            background_repeat: PictureRepeat::NoRepeat,
            background_gradient: false,
            background_gradient_angle: 180.0,
            background_gradient_from: "#00000000".into(),
            background_gradient_to: "#00000000".into(),
            background_image_opacity: 1.0,
            background_mask: false,
            background_mask_angle: 90.0,
            background_mask_size: PictureSize::Cover,
            background_mask_position: PicturePosition::default(),
            background_mask_stops: "transparent, black".into(),
            font_family: "JetBrains Mono".into(),
            font_fallbacks: Vec::new(),
            cjk_font: String::new(),
            font_size: 13.0,
            font_weight: 400.0,
            line_height: 1.2,
            text_antialias: Antialias::Grayscale,
            ligatures: true,
            cursor_style: CursorStyle::Block,
            cursor_blink: true,
            cursor_smooth: true,
            background_opacity: 0.88,
            background_blur: true,
            backdrop: Backdrop::Acrylic,
            padding_x: 10.0,
            padding_y: 8.0,
            extend_padding_background: true,
            scrollback: 10_000,
            option_as_alt: OptionAsAlt::Off,
            natural_text_editing: cfg!(target_os = "macos"),
            copy_on_select: false,
            right_click_paste: cfg!(windows),
            paste_protection: true,
            confirm_quit: true,
            restore_sessions: true,
            ely: true,
            ely_left: 140.0,
            ely_low: false,
            check_updates: true,
            control: false,
            show_sessions: true,
            middle_close: true,
            session_strip: false,
            dropped_drag_sessions: None,
            dropped_session_menu: None,
            dropped_files_menu: None,
            show_panel: true,
            panel: PanelTab::Git,
            sessions_width: 240.0,
            panel_width: 240.0,
            window_width: 1200.0,
            window_height: 760.0,
            window_columns: 0,
            window_rows: 0,
            window_place: None,
            window_maximized: false,
        }
    }
}

pub const INTERFACE_SIZE: RangeInclusive<u8> = 12..=16;
pub const FONT_SIZE: RangeInclusive<f32> = 6.0..=72.0;
pub const FONT_WEIGHT: RangeInclusive<f32> = 100.0..=900.0;
pub const LINE_HEIGHT: RangeInclusive<f32> = 1.0..=2.0;
pub const OPACITY: RangeInclusive<f32> = 0.0..=1.0;
pub const PADDING: RangeInclusive<f32> = 0.0..=64.0;
pub const SCROLLBACK: RangeInclusive<u32> = 0..=100_000;
pub const COLUMN: RangeInclusive<f32> = 160.0..=960.0;
pub const WINDOW: RangeInclusive<f32> = 100.0..=16384.0;
pub const ELY_LEFT: RangeInclusive<f32> = 0.0..=16384.0;
pub const PLACE: RangeInclusive<f32> = -32768.0..=32768.0;
pub const GRADIENT_ANGLE: RangeInclusive<f32> = 0.0..=360.0;

impl Settings {
    /// Every value inside its range, every theme built in; the error names the field.
    pub fn validate(&self) -> anyhow::Result<()> {
        lines::check(self)?;
        within("interface_size", self.interface_size, &INTERFACE_SIZE)?;
        crate::keymap::check(&self.shortcuts)?;
        crate::keymap::check_pinned(&self.pinned)?;
        within("font_size", self.font_size, &FONT_SIZE)?;
        within("font_weight", self.font_weight, &FONT_WEIGHT)?;
        within("line_height", self.line_height, &LINE_HEIGHT)?;
        within("background_opacity", self.background_opacity, &OPACITY)?;
        let angle = &GRADIENT_ANGLE;
        within(
            "background_gradient_angle",
            self.background_gradient_angle,
            angle,
        )?;
        color(&self.background_gradient_from).context("background_gradient_from")?;
        color(&self.background_gradient_to).context("background_gradient_to")?;
        let picture = self.background_image_opacity;
        within("background_image_opacity", picture, &OPACITY)?;
        within("background_mask_angle", self.background_mask_angle, angle)?;
        let stops = &self.background_mask_stops;
        Mask::new(self.background_mask_angle, stops, (1.0, 1.0))
            .context("background_mask_stops")?;
        within("padding_x", self.padding_x, &PADDING)?;
        within("padding_y", self.padding_y, &PADDING)?;
        within("scrollback", self.scrollback, &SCROLLBACK)?;
        within("sessions_width", self.sessions_width, &COLUMN)?;
        within("panel_width", self.panel_width, &COLUMN)?;
        within("window_width", self.window_width, &WINDOW)?;
        within("window_height", self.window_height, &WINDOW)?;
        cells::check((self.window_columns, self.window_rows))?;
        within("ely_left", self.ely_left, &ELY_LEFT)?;
        if let Some(place) = &self.window_place {
            anyhow::ensure!(!place.display.is_empty(), "window_place names no display");
            within("window_place", place.x, &PLACE)?;
            within("window_place", place.y, &PLACE)?;
        }
        for (field, id) in [
            ("theme", Some(&self.theme)),
            ("dark_theme", self.dark_theme.as_ref()),
        ] {
            if let Some(id) = id {
                let custom = self.custom_themes.iter().any(|theme| theme.id == *id);
                anyhow::ensure!(
                    themes::known(id) || custom,
                    "{field} is {id:?}, no built-in or custom theme"
                );
            }
        }
        for (at, theme) in self.custom_themes.iter().enumerate() {
            theme.theme()?;
            anyhow::ensure!(
                !self.custom_themes[..at]
                    .iter()
                    .any(|other| other.id == theme.id),
                "custom_themes holds {} twice",
                theme.id
            );
        }
        if !self.background_image.is_empty() {
            full("background_image", &self.background_image)?;
        }
        anyhow::ensure!(!self.font_family.is_empty(), "font_family is empty");
        anyhow::ensure!(
            !self.font_fallbacks.iter().any(String::is_empty),
            "font_fallbacks holds an empty family"
        );
        if !self.shell.is_empty() {
            program::form(&self.shell)?;
        }
        if !self.start_folder.is_empty() {
            full("start_folder", &self.start_folder)?;
        }
        for (at, profile) in self.profiles.iter().enumerate() {
            profile.check()?;
            anyhow::ensure!(
                !self.profiles[..at]
                    .iter()
                    .any(|other| other.name == profile.name),
                "profiles holds {} twice",
                profile.name
            );
        }
        snippets::check(&self.snippets)?;
        anyhow::ensure!(
            self.start_in != StartIn::Folder || !self.start_folder.is_empty(),
            "start_in is folder, but start_folder names none"
        );
        Ok(())
    }

    /// Each value naming a program, folder or picture outside the file, where it differs from `was`, names one that is there; the error names the field.
    pub fn found(&self, was: &Settings) -> anyhow::Result<()> {
        if !self.shell.is_empty() && self.shell != was.shell {
            program::console(&program_path(&self.shell)?).context("shell")?;
        }
        if !self.start_folder.is_empty() && self.start_folder != was.start_folder {
            start_folder(&self.start_folder)?;
        }
        if !self.background_image.is_empty() && self.background_image != was.background_image {
            background_image(&self.background_image)?;
        }
        for profile in &self.profiles {
            if !was.profiles.contains(profile) {
                profile.found()?;
            }
        }
        Ok(())
    }
}

/// `value` of `field` is a full path.
fn full(field: &str, value: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        Path::new(value).is_absolute(),
        "{field} is {value:?}, not a full path"
    );
    Ok(())
}

/// The background picture: a full path to a file.
pub fn background_image(image: &str) -> anyhow::Result<PathBuf> {
    let path = Path::new(image);
    anyhow::ensure!(
        path.is_absolute(),
        "background_image is {image:?}, not a full path"
    );
    anyhow::ensure!(
        path.is_file(),
        "background_image is {image:?}, which names no file"
    );
    Ok(path.to_path_buf())
}

/// `folder` to start sessions in: a full path that exists.
pub fn start_folder(folder: &str) -> anyhow::Result<PathBuf> {
    let path = Path::new(folder);
    anyhow::ensure!(
        path.is_absolute(),
        "start_folder is {folder:?}, not a full path"
    );
    anyhow::ensure!(
        path.is_dir(),
        "start_folder is {folder:?}, which names no folder"
    );
    Ok(path.to_path_buf())
}

fn within<T: PartialOrd + std::fmt::Display>(
    field: &str,
    value: T,
    range: &RangeInclusive<T>,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        range.contains(&value),
        "{field} is {value}, outside {} to {}",
        range.start(),
        range.end()
    );
    Ok(())
}

mod cells;
mod lines;
mod program;

pub use cells::{COLUMNS, ROWS};
pub use lines::{COMMAND_ROWS, flat, one_line};
#[cfg(windows)]
pub use program::alias;
pub use program::{console, gone, program_path, program_path_in};
#[cfg(test)]
use program::{find, program};

#[cfg(test)]
mod tests;
