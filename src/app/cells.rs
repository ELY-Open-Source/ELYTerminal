//! The main window opened at the cells the settings name.

use gpui::{App, WindowHandle};

use crate::{settings::SettingsStore, workspace::Workspace};

/// Sizes `main` so its shown pane holds the cells the settings name, over the kept size.
pub fn in_cells(main: WindowHandle<Workspace>, cx: &mut App) -> anyhow::Result<()> {
    let settings = SettingsStore::get(cx);
    let cells = (settings.window_columns, settings.window_rows);
    if cells == (0, 0) {
        return Ok(());
    }
    main.update(cx, |workspace, _, cx| {
        let terminal = workspace.sessions()[workspace.shown()].terminal().clone();
        terminal.update(cx, |terminal, cx| terminal.open_at(cells, cx));
    })
}
