//! A start that fails says why in a dialog, since a release build on Windows logs to no console.

use ely_gpui_component::i18n::{I18n, text};
use gpui::{
    App, AppContext as _, Bounds, Context, IntoElement, PromptLevel, Render, Task, Window,
    WindowBounds, WindowOptions, div, px, size,
};

use crate::{i18n, settings::Language};

/// The dialog's window; the dialog is all it shows.
struct Refused;

impl Render for Refused {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Logs `error`, shows it with Quit and Open settings file, opens that file and asks again until Quit; the task fails when its window does not open.
pub fn refused(error: &anyhow::Error, cx: &mut App) -> Task<anyhow::Result<()>> {
    log::error!("{error:#}");
    // The settings may be what failed, so their language may be unknown.
    if !cx.has_global::<I18n>() {
        cx.set_global(i18n::catalogs(Language::English));
    }
    let title = text(cx, "et.start.failed", &[]);
    let quit = text(cx, "et.start.quit", &[]);
    let open = text(cx, "et.start.open_settings", &[]);
    let detail = format!("{error:#}");
    let file = match crate::stored::stored() {
        Ok(stored) => Some(stored.settings.clone()),
        Err(error) => {
            log::error!("app: the refused start offers no settings file: {error:#}");
            None
        }
    };
    let bounds = Bounds::centered(None, size(px(480.), px(240.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..WindowOptions::default()
    };
    let opening = cx.open_window(options, move |window, cx| {
        window
            .spawn(cx, async move |cx| {
                loop {
                    let answers = match file {
                        Some(_) => vec![quit.as_ref(), open.as_ref()],
                        None => vec![quit.as_ref()],
                    };
                    let answer = cx.update(|window, cx| {
                        window.prompt(PromptLevel::Critical, &title, Some(&detail), &answers, cx)
                    });
                    let Ok(answer) = answer else {
                        return log::info!("app: the refused start's window is gone");
                    };
                    match (answer.await, &file) {
                        (Ok(1), Some(file)) => {
                            log::info!("app: the refused start opens {}", file.display());
                            if let Err(error) = cx.update(|_, cx| cx.open_with_system(file)) {
                                return log::error!(
                                    "app: the refused start opens nothing: {error:#}"
                                );
                            }
                        }
                        _ => break,
                    }
                }
                log::info!("app: the refused start is read; quitting");
                if let Err(error) = cx.update(|_, cx| cx.quit()) {
                    log::error!("app: the refused start does not quit: {error:#}");
                }
            })
            .detach();
        window.on_window_should_close(cx, |_, cx| {
            log::info!("app: the refused start's window closes; quitting");
            cx.quit();
            true
        });
        cx.new(|_| Refused)
    });
    cx.spawn(async move |_| {
        opening.await?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::refused;

    #[gpui::test]
    fn a_refused_start_opens_the_settings_file_and_asks_again_until_quit(cx: &mut TestAppContext) {
        let file = crate::stored::stored()
            .expect("a settings path")
            .settings
            .clone();
        cx.update(|cx| refused(&anyhow::anyhow!("settings: a bad file"), cx).detach());
        cx.run_until_parked();
        cx.simulate_prompt_answer("Open settings file");
        cx.run_until_parked();
        assert_eq!(cx.opened_path(), Some(file));
        assert!(cx.has_pending_prompt(), "the dialog stays up");
        cx.simulate_prompt_answer("Quit");
        cx.run_until_parked();
        assert!(!cx.has_pending_prompt());
    }
}
