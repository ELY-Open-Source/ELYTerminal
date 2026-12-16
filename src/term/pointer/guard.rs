//! The question before a paste a shell would run at once.

use alacritty_terminal::term::TermMode;
use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    i18n::text,
    overlays::{Close, Dialog},
    theme::{ActiveTheme, TextSize},
    typography::Caption,
};
use gpui::{App, Context, ParentElement, Styled, div};

use crate::{sessions::plain, settings::SettingsStore, term::view::TerminalView};

/// The lines a preview shows.
const SHOWN: usize = 8;

/// What goes without a question: while `asking`, line breaks at a one-line paste's end drop; `None` when a line break outside a bracketed paste would run what came before it.
pub(super) fn sent(text: &str, bracketed: bool, asking: bool) -> Option<&str> {
    if !asking || bracketed || text.is_empty() {
        return Some(text);
    }
    let line = text.trim_end_matches(['\n', '\r']);
    (!line.is_empty() && !line.contains(['\n', '\r'])).then_some(line)
}

/// Its lines, broken at CR LF, CR or LF, as a shell reads them.
fn lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text
        .split("\r\n")
        .flat_map(|part| part.split(['\r', '\n']))
        .collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines
}

impl TerminalView {
    /// Pastes `text`, or holds it for the user's word when a shell would run it; nothing once held.
    pub(super) fn guard(&mut self, text: String, cx: &mut Context<Self>) {
        if self.kept {
            return log::debug!("terminal {}: held, so a paste goes nowhere", self.pty.pid);
        }
        let bracketed = self
            .pty
            .term
            .lock()
            .mode()
            .contains(TermMode::BRACKETED_PASTE);
        let asking = SettingsStore::get(cx).paste_protection;
        let Some(sent) = sent(&text, bracketed, asking) else {
            log::info!(
                "terminal {}: a paste of {} lines waits for the user",
                self.pty.pid,
                lines(&text).len()
            );
            self.pasting = Some(text);
            return cx.notify();
        };
        if sent.len() < text.len() {
            log::info!(
                "terminal {}: a one-line paste drops {} line-break characters at its end",
                self.pty.pid,
                text.len() - sent.len()
            );
        }
        // One mode for check and send.
        self.paste_as(sent, bracketed, cx);
    }

    /// The user's word on the held paste.
    fn settle(&mut self, go: bool, cx: &mut Context<Self>) {
        let Some(text) = self.pasting.take() else {
            return;
        };
        log::info!(
            "terminal {}: the held paste {}",
            self.pty.pid,
            if go { "goes" } else { "is dropped" }
        );
        if go {
            self.paste_text(&text, cx);
        }
        cx.notify();
    }

    /// The question over the window; Paste takes focus so Enter pastes, Escape cancels.
    pub(in crate::term) fn paste_prompt(&self, cx: &Context<Self>) -> Option<Dialog> {
        let pasting = self.pasting.as_ref()?;
        let lines = lines(pasting);
        let count = lines.len();
        let view = cx.entity();
        let settle = move |go| {
            let view = view.clone();
            move |cx: &mut App| view.update(cx, |view, cx| view.settle(go, cx))
        };
        let closed = settle(false);
        let theme = cx.theme();
        let shown = lines
            .into_iter()
            .take(SHOWN)
            .map(|line| div().child(plain(line)));
        let more = count.saturating_sub(SHOWN);
        let rest = (more > 0)
            .then(|| Caption::new(text(cx, "et.paste.more", &[("count", &more.to_string())])));
        let preview = div()
            .flex()
            .flex_col()
            .text_size(theme.text_size(TextSize::Sm))
            .text_color(theme.colors.fg)
            .children(shown)
            .children(rest);
        let button = |id: &'static str, key: &str, go, variant| {
            let label = text(cx, key, &[]);
            let pick = settle(go);
            let focus = go.then(|| self.paste_focus.clone());
            move |close: Close| {
                let button =
                    Button::new(id, label)
                        .variant(variant)
                        .on_click(move |_, window, cx| {
                            pick(cx);
                            close(window, cx);
                        });
                match focus {
                    Some(focus) => button.focus_handle(&focus),
                    None => button,
                }
            }
        };
        Some(
            Dialog::new(
                "paste-guard",
                text(cx, "et.paste.title", &[("count", &count.to_string())]),
                move |_, cx| closed(cx),
            )
            .detail(text(cx, "et.paste.detail", &[]))
            .focus_first(self.paste_focus.clone())
            .child(preview)
            .action(button(
                "paste-cancel",
                "et.paste.cancel",
                false,
                ButtonVariant::Secondary,
            ))
            .action(button(
                "paste-go",
                "et.paste.go",
                true,
                ButtonVariant::Primary,
            )),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{lines, sent};

    #[test]
    fn a_line_break_outside_a_bracketed_paste_asks() {
        assert_eq!(sent("rm -rf build\nmake\n", false, true), None);
        assert_eq!(sent("one\rtwo", false, true), None);
        assert_eq!(sent("one line", false, true), Some("one line"));
        assert_eq!(sent("", false, true), Some(""));
        assert_eq!(
            sent("two\nlines", true, true),
            Some("two\nlines"),
            "a bracketed paste runs nothing"
        );
    }

    #[test]
    fn line_breaks_at_the_end_alone_drop_and_the_line_goes() {
        let lines = ["ls", " ls -la ", "echo 'a b'", "  ", "x"];
        let ends = ["\n", "\r", "\r\n", "\n\n", "\r\n\r\n", "\n\r\n\r"];
        for line in lines {
            for end in ends {
                let text = format!("{line}{end}");
                assert_eq!(sent(&text, false, true), Some(line), "{text:?}");
                assert_eq!(
                    sent(&text, true, true),
                    Some(text.as_str()),
                    "{text:?} bracketed"
                );
                for before in ["\n", "\r", "\r\n"] {
                    let two = format!("{line}{before}{line}{end}");
                    assert_eq!(sent(&two, false, true), None, "{two:?}");
                }
                assert_eq!(sent(end, false, true), None, "{end:?} alone asks");
                for off in [text.as_str(), end, &format!("{line}\n{line}{end}")] {
                    assert_eq!(
                        sent(off, false, false),
                        Some(off),
                        "{off:?} with the ask off"
                    );
                }
                let spaces = format!("{line}{end}  ");
                assert_eq!(sent(&spaces, false, true), None, "{spaces:?}");
            }
        }
    }

    #[test]
    fn a_lone_cr_breaks_a_line_as_lf_and_cr_lf_do() {
        assert_eq!(lines("one\rtwo\rthree"), ["one", "two", "three"]);
        assert_eq!(lines("a\r\nb\nc\r\n"), ["a", "b", "c"]);
        assert_eq!(lines("a\n\nb"), ["a", "", "b"]);
    }
}
