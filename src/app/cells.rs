//! The main window sized to the cells the settings name, at the start and at each change.

use gpui::{App, Context, WindowHandle};

use crate::{
    settings::{Settings, SettingsStore},
    workspace::Workspace,
};

/// Sizes `main` so its shown pane holds the cells the settings name, over the kept size, now and at each change.
pub fn in_cells(main: WindowHandle<Workspace>, cx: &mut App) -> anyhow::Result<()> {
    main.update(cx, |workspace, _, cx| watch(workspace, cx, arm))
}

/// Calls `arm` with the cells the settings name, now when set and at each change to a set pair.
fn watch<T: 'static>(
    this: &mut T,
    cx: &mut Context<T>,
    arm: fn(&mut T, (u16, u16), &mut Context<T>),
) {
    let mut cells = named(SettingsStore::get(cx));
    if cells != (0, 0) {
        arm(this, cells, cx);
    }
    cx.observe_global::<SettingsStore>(move |this, cx| {
        let now = named(SettingsStore::get(cx));
        if let Some((columns, rows)) = armed(cells, now) {
            log::info!("app: the initial size changes to {columns} by {rows} cells");
            arm(this, now, cx);
        }
        cells = now;
    })
    .detach();
}

fn named(settings: &Settings) -> (u16, u16) {
    (settings.window_columns, settings.window_rows)
}

/// The cells a change from `was` to `now` sizes the window to; none when off or unchanged.
fn armed(was: (u16, u16), now: (u16, u16)) -> Option<(u16, u16)> {
    (now != was && now != (0, 0)).then_some(now)
}

fn arm(workspace: &mut Workspace, cells: (u16, u16), cx: &mut Context<Workspace>) {
    let terminal = workspace.sessions()[workspace.shown()].terminal().clone();
    terminal.update(cx, |terminal, cx| {
        terminal.open_at(cells, cx);
        cx.notify();
    });
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, Context, TestAppContext};

    use super::watch;
    use crate::settings::{Settings, SettingsStore};

    /// The cells each arm got.
    struct Armed(Vec<(u16, u16)>);

    fn record(armed: &mut Armed, cells: (u16, u16), _: &mut Context<Armed>) {
        armed.0.push(cells);
    }

    #[gpui::test]
    fn a_store_change_arms_the_new_cells_and_off_or_others_nothing(cx: &mut TestAppContext) {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("cells-test-{}", std::process::id()));
        if folder.exists() {
            std::fs::remove_dir_all(&folder).expect("a stale test folder goes");
        }
        let settings = Settings {
            window_columns: 80,
            window_rows: 24,
            ..Settings::default()
        };
        cx.update(|cx| cx.set_global(SettingsStore::new(settings, folder.join("settings.json"))));
        let armed = cx.new(|cx| {
            let mut armed = Armed(Vec::new());
            watch(&mut armed, cx, record);
            armed
        });
        let edits: [fn(&mut Settings); 5] = [
            |settings| settings.window_columns = 120,
            |settings| settings.font_size = 15.0,
            |settings| (settings.window_columns, settings.window_rows) = (0, 0),
            |settings| (settings.window_columns, settings.window_rows) = (100, 30),
            |settings| settings.window_rows = 40,
        ];
        for edit in edits {
            cx.update(|cx| SettingsStore::update(cx, edit))
                .expect("the edit saves");
            cx.run_until_parked();
        }
        let got = armed.read_with(cx, |armed, _| armed.0.clone());
        std::fs::remove_dir_all(&folder).expect("the test folder goes");
        assert_eq!(got, [(80, 24), (120, 24), (100, 30), (100, 40)]);
    }
}
