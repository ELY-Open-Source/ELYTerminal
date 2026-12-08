//! What the main window answers a program asking through the control door.

use anyhow::{Context as _, bail};
use gpui::{Context, Window};

use super::Workspace;
use crate::control::{USAGE, existing};

impl Workspace {
    /// Answers `words`: the sessions, a new session's number, a session's last rows, or text or keys typed into one.
    pub fn asked(
        &mut self,
        words: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<String> {
        let (verb, rest) = words.split_first().context("no command")?;
        match (verb.as_str(), rest) {
            ("sessions", []) => return Ok(self.listed(cx)),
            ("new", [] | [_]) => {
                let folder = rest.first().map(|folder| existing(folder)).transpose()?;
                let pid = self.new_session_in(folder.clone(), window, cx)?;
                match folder {
                    Some(folder) => {
                        log::info!("control: opened session {pid} in {}", folder.display())
                    }
                    None => log::info!("control: opened session {pid} where Start in says"),
                }
                return Ok(format!("{pid}\n"));
            }
            ("new", _) => bail!("{verb} does not take that\n{USAGE}"),
            _ => {}
        }
        let (id, rest) = rest
            .split_first()
            .with_context(|| format!("{verb} of which session?\n{USAGE}"))?;
        let pid: u32 = id
            .parse()
            .with_context(|| format!("{id} is no session's number"))?;
        let terminal = self
            .sessions
            .iter()
            .flat_map(|session| &session.panes)
            .map(|pane| &pane.terminal)
            .find(|terminal| terminal.read(cx).pid() == pid)
            .with_context(|| format!("no session {pid}; `elyterminal ctl sessions` lists them"))?
            .clone();
        match (verb.as_str(), rest) {
            ("read", []) => Ok(terminal.read(cx).tail(None) + "\n"),
            ("read", [count]) => {
                let count = count
                    .parse()
                    .with_context(|| format!("{count} is no count of lines"))?;
                Ok(terminal.read(cx).tail(Some(count)) + "\n")
            }
            ("send", [text]) => {
                terminal.update(cx, |view, cx| view.typed(text, cx));
                Ok(String::new())
            }
            ("key", keys) if !keys.is_empty() => {
                terminal.update(cx, |view, cx| view.keyed(keys, cx))?;
                Ok(String::new())
            }
            _ => bail!("{verb} does not take that\n{USAGE}"),
        }
    }

    /// Each pane on a line: its number, * for the one shown, its session's name and its folder, tabs between.
    fn listed(&self, cx: &Context<Self>) -> String {
        let mut lines = String::new();
        for (index, session) in self.sessions.iter().enumerate() {
            for (at, pane) in session.panes.iter().enumerate() {
                let shown = if index == self.active && at == session.focused {
                    "*"
                } else {
                    ""
                };
                let pid = pane.terminal.read(cx).pid();
                let folder = pane.folder.display();
                lines += &format!("{pid}\t{shown}\t{}\t{folder}\n", session.named());
            }
        }
        lines
    }
}
