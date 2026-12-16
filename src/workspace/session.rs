use std::path::PathBuf;

use anyhow::Context as _;
use gpui::{Context, EntityId, Window};

use super::{Workspace, said};
use crate::{
    sessions::Program,
    settings::{SettingsStore, StartIn},
    term::{
        Events, Launch, Pty, config,
        shell::{ShellIntegration, Start, command, folder_or_home, launch, shell_or_default},
        spawn,
    },
};

impl Workspace {
    /// Shows the next session, or the one before, round the ends.
    pub(super) fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.sessions.len();
        let by = if forward { 1 } else { count - 1 };
        self.select((self.active + by) % count, window, cx);
    }

    /// A session of the set shell, where Start in says.
    pub(super) fn new_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = self.new_session_in(None, window, cx) {
            said(vec![("et.session.failed", error)], window, cx);
        }
    }

    /// A session of the set shell, in `folder` or where Start in says, shown; its pty's process id.
    pub(super) fn new_session_in(
        &mut self,
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<u32> {
        let (start, folder_gone) = match folder {
            Some(folder) => (Start::In(folder), None),
            None => self.start_in(cx),
        };
        let (shell, shell_gone) = shell_or_default(&SettingsStore::get(cx).shell);
        let program = Program {
            shell: shell.to_string(),
            ..Program::default()
        };
        self.open(program, start, None, window, cx)?;
        let notices = [
            ("et.start.shell_gone", shell_gone),
            ("et.start.folder_gone", folder_gone),
        ];
        said(
            notices
                .into_iter()
                .filter_map(|(key, gone)| Some((key, gone?)))
                .collect(),
            window,
            cx,
        );
        Ok(self.sessions[self.active].pane().terminal.read(cx).pid())
    }

    /// A profile's session: `shell` with `args`, in `folder` or where Start in says.
    pub fn profile(
        &mut self,
        (shell, args): (String, Vec<String>),
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (start, gone) = match folder {
            Some(folder) => (Start::In(folder), None),
            None => self.start_in(cx),
        };
        log::info!("app: a profile opens {shell} with {} arguments", args.len());
        let program = Program {
            shell,
            args,
            ..Program::default()
        };
        match self.open(program, start, None, window, cx) {
            Ok(()) => said(
                gone.map(|gone| ("et.start.folder_gone", gone))
                    .into_iter()
                    .collect(),
                window,
                cx,
            ),
            Err(error) => said(vec![("et.profile.failed", error)], window, cx),
        }
    }

    /// Where Start in puts a new session; home, with why, when its folder is gone.
    fn start_in(&self, cx: &Context<Self>) -> (Start, Option<anyhow::Error>) {
        let settings = SettingsStore::get(cx);
        match settings.start_in {
            StartIn::Home => (Start::Home, None),
            StartIn::Session => {
                let start = (self.sessions.get(self.active)).map_or(Start::Home, |session| {
                    Start::In(session.pane().folder.clone())
                });
                (start, None)
            }
            StartIn::Folder => folder_or_home(&settings.start_folder),
        }
    }

    /// Session `id` again: the shell it runs, in the folder it last reported.
    pub fn duplicate(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Some((program, folder, index)) = self
            .sessions
            .iter()
            .enumerate()
            .find(|(_, session)| session.id == id)
            .map(|(index, session)| {
                let pane = session.pane();
                (pane.program.clone(), pane.folder.clone(), index)
            })
        else {
            log::error!("app: there is no session {id:?} to duplicate");
            return;
        };
        log::info!("app: session {id:?} duplicates into {}", folder.display());
        if let Err(error) = self.open(program, Start::In(folder), Some(index + 1), window, cx) {
            log::error!("app: no duplicate session: {error:#}");
        }
    }

    /// The shown shell in `folder`, right after the shown row.
    pub fn here(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let program = self
            .sessions
            .get(self.active)
            .map(|session| session.pane().program.clone())
            .context("app: no active session for the chosen folder")?;
        log::info!("app: session here {}", folder.display());
        let at = Some(self.active + 1);
        self.open(program, Start::In(folder), at, window, cx)
    }

    /// Shows a session Windows handed over, last.
    #[cfg(windows)]
    pub fn adopt(
        &mut self,
        started: (Pty, Events, Launch),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add(started, Program::default(), window, cx);
        let id = self.sessions[self.sessions.len() - 1].id;
        self.arrange();
        let index = (self.sessions.iter())
            .position(|session| session.id == id)
            .expect("the session handed over");
        self.select(index, window, cx);
    }

    /// Starts `program` from `start`, its pty sized as the first layout will fit it.
    pub(super) fn started(
        &self,
        program: &Program,
        start: Start,
        cx: &Context<Self>,
    ) -> anyhow::Result<(Pty, Events, Launch)> {
        let Program {
            shell,
            args,
            written,
            ..
        } = program;
        let launch = match (written, start) {
            (true, Start::In(folder)) => command(shell, args, folder)?,
            (true, Start::Home) => anyhow::bail!("app: a written program starts in a folder"),
            (false, start) => launch(shell, args, start, &cx.global::<ShellIntegration>().0)?,
        };
        let (pty, events) = spawn(&launch, (80, 24), (8, 16), config(SettingsStore::get(cx)))?;
        Ok((pty, events, launch))
    }

    /// Shows a session of `program` from `start`, at `at` or last.
    fn open(
        &mut self,
        program: Program,
        start: Start,
        at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let started = self.started(&program, start, cx)?;
        self.add(started, program, window, cx);
        let last = self.sessions.len() - 1;
        if let Some(at) = at.map(|at| at.min(last)) {
            // It joins the group of the row it lands after.
            let before = at
                .checked_sub(1)
                .and_then(|before| self.sessions[before].group);
            self.sessions[last].group = before;
            self.move_session(last, at);
        }
        let id = self.sessions[at.map_or(last, |at| at.min(last))].id;
        self.arrange();
        let index = (self.sessions.iter())
            .position(|session| session.id == id)
            .expect("the session opened");
        self.select(index, window, cx);
        Ok(())
    }
}
