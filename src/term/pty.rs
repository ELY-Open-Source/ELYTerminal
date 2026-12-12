use std::{
    borrow::Cow,
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[cfg(windows)]
use alacritty_terminal::tty;
use alacritty_terminal::{
    event::{Event, EventListener, Notify, OnResize, WindowSize},
    event_loop::{EventLoop, Msg, Notifier},
    sync::FairMutex,
    term::{Config, Term, test::TermSize},
    vte::ansi::CursorShape,
};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

use super::{
    clipboard::Packet,
    drop::Quote,
    graphics::{Graphics, Shared},
    marks::Mark,
    mouse::MouseMode,
    notify::Ask,
    status::{Holder, Status},
    tap::{Tapped, Wake},
};
use crate::settings::{CursorStyle, Settings};

/// What a session hears from its pty.
#[derive(Debug)]
pub enum PtyEvent {
    Term(Event),
    /// A folder, and the host it lies on when another.
    Folder(PathBuf, Option<String>),
    Mouse(MouseMode),
    /// An OSC 133 mark, and who held the terminal then.
    Mark(Mark, Holder),
    /// OSC 7501 status, with the group holding the terminal then.
    Status(Status, Option<i32>),
    /// OSC 9, 777 or 99, with the terminal's group then.
    Ask(Ask, Option<i32>),
    /// A title a program set, in the output's order: OSC 0 or 2, or the title stack's pop.
    Title(String),
    /// A full reset, `ESC c`.
    Reset,
    /// kitty's clipboard protocol, OSC 5522.
    Clipboard(Packet),
    /// win32-input-mode set or reset.
    #[cfg(windows)]
    Win32(bool),
}

/// Hands the grid's events to the session; `pid` names the program in logs.
#[derive(Clone)]
pub struct Listener {
    sender: UnboundedSender<PtyEvent>,
    pid: u32,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        if let Event::ChildExit(status) = &event {
            log::info!("pty {}: the program ended, {status}", self.pid);
        }
        if self.sender.unbounded_send(PtyEvent::Term(event)).is_err() {
            log::debug!("pty {}: an event after its session closed", self.pid);
        }
    }
}

/// A program, the folder it starts in, and variables over the app's own.
#[derive(Clone, Debug)]
pub struct Launch {
    /// None runs the login shell.
    pub program: Option<(String, Vec<String>)>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    /// Shell integration makes it report its folder.
    pub reports: bool,
    /// How its shell reads a path dropped on it.
    pub quote: Quote,
}

/// A running program on a pseudo-terminal and the grid it draws into.
pub struct Pty {
    pub term: Arc<FairMutex<Term<Listener>>>,
    pub pid: u32,
    pub quote: Quote,
    /// Its kitty graphics: the parser writes them, the view draws.
    pub graphics: Arc<Mutex<Shared>>,
    /// Asks the tap's next read to carry Reset input modes.
    pub(super) wake: Arc<Wake>,
    notifier: Notifier,
    #[cfg(unix)]
    master: std::fs::File,
    /// macOS's `login` runs it, whose child is the session's shell.
    #[cfg(target_os = "macos")]
    pub(super) login: bool,
    /// A handed session's launcher, which may exit while the console lives on.
    #[cfg(windows)]
    pub(super) launcher: Option<std::os::windows::io::OwnedHandle>,
}

/// What a pty reports, in order.
pub type Events = UnboundedReceiver<PtyEvent>;

#[cfg(unix)]
type Raw = super::unix::Pty;
#[cfg(windows)]
pub type Raw = tty::Pty;

/// The grid's options from the settings: scrollback, the cursor programs start from, kitty keys.
pub fn config(settings: &Settings) -> Config {
    let shape = match settings.cursor_style {
        CursorStyle::Block => CursorShape::Block,
        CursorStyle::Bar => CursorShape::Beam,
        CursorStyle::Underline => CursorShape::Underline,
        CursorStyle::Hollow => CursorShape::HollowBlock,
    };
    Config {
        scrolling_history: settings.scrollback as usize,
        default_cursor_style: alacritty_terminal::vte::ansi::CursorStyle {
            shape,
            blinking: settings.cursor_blink,
        },
        kitty_keyboard: true,
        ..Config::default()
    }
}

/// What every session's environment says of the terminal.
const NAMES: [(&str, &str); 4] = [
    ("TERM", "xterm-256color"),
    ("COLORTERM", "truecolor"),
    ("TERM_PROGRAM", "elyterminal"),
    ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION")),
];

/// Starts `launch` on a pty of `columns` by `lines` cells, each `cell` pixels.
pub fn spawn(
    launch: &Launch,
    (columns, lines): (usize, usize),
    cell: (u16, u16),
    config: Config,
) -> anyhow::Result<(Pty, Events)> {
    // Windows reads the registry afresh, so a folder added since this process opened still reaches a session.
    #[cfg(windows)]
    let env = {
        let mut env = super::env::fresh()?;
        for (name, value) in NAMES {
            env.set(name, value.into());
        }
        if env.get("LANG").is_none() {
            env.set("LANG", "en_US.UTF-8".into());
        }
        for (name, value) in &launch.env {
            env.set(name, value.clone());
        }
        env.into_map()
    };
    #[cfg(not(windows))]
    let env = {
        let mut env: HashMap<String, String> =
            HashMap::from(NAMES.map(|(name, value)| (name.into(), value.into())));
        if std::env::var_os("LANG").is_none() {
            env.insert("LANG".into(), "en_US.UTF-8".into());
        }
        env.extend(launch.env.iter().cloned());
        env
    };
    let size = fit(columns, lines, cell);
    let raw = start(launch, env, size).map_err(|error| {
        anyhow::anyhow!(
            "pty: cannot start {:?} in {}: {error}",
            launch.program,
            launch.cwd.display()
        )
    })?;
    let pid = child_id(&raw)?;
    log::info!(
        "pty {pid}: started {:?} in {}",
        launch.program,
        launch.cwd.display()
    );
    let login = cfg!(target_os = "macos") && launch.program.is_none();
    // Command ends reset only where the session starts an interactive shell, not `-e ssh`.
    let shell = launch.reports
        || (launch.program.as_ref())
            .is_none_or(|(program, args)| super::shell::starts(program, args));
    let shell = (shell, super::shell::token(&launch.env));
    run(raw, pid, (launch.quote, login, shell), size, cell, config)
}

/// A session Windows handed over: its program and its folder unknown, home stands for both.
#[cfg(windows)]
pub fn adopt(
    handoff: crate::defterm::Handoff,
    config: Config,
) -> anyhow::Result<(Pty, Events, Launch)> {
    let crate::defterm::Handoff {
        pty: raw,
        launcher,
        pid,
        name,
        ..
    } = handoff;
    let quote = match &name {
        Some(name) => super::shell::quote_for(name.as_ref()),
        None => {
            log::warn!("pty {pid}: the handed program is unnamed; paths drop as cmd reads them");
            Quote::Cmd
        }
    };
    let launch = Launch {
        program: None,
        cwd: dirs::home_dir().ok_or_else(|| anyhow::anyhow!("pty {pid}: no home folder"))?,
        env: Vec::new(),
        reports: false,
        quote,
    };
    log::info!("pty {pid}: Windows handed over {name:?}");
    let (mut pty, events) = run(
        raw,
        pid,
        (launch.quote, false, (false, None)),
        fit(80, 24, (8, 16)),
        (8, 16),
        config,
    )?;
    pty.launcher = Some(launcher);
    Ok((pty, events, launch))
}

/// Runs the grid and its event loop on `raw`.
#[cfg_attr(windows, allow(unused_variables))]
fn run(
    raw: Raw,
    pid: u32,
    (quote, login, shell): (Quote, bool, (bool, Option<&str>)),
    size: WindowSize,
    cell: (u16, u16),
    config: Config,
) -> anyhow::Result<(Pty, Events)> {
    #[cfg(unix)]
    let master = raw
        .master()
        .map_err(|error| anyhow::anyhow!("pty {pid}: no copy of the master: {error}"))?;
    let (sender, events) = unbounded();
    let listener = Listener {
        sender: sender.clone(),
        pid,
    };
    let grid = TermSize::new(size.num_cols.into(), size.num_lines.into());
    let mut term = Term::new(config, &grid, listener.clone());
    let graphics = Graphics::new(pid, (size.num_cols.into(), size.num_lines.into()), cell);
    let shared = graphics.shared();
    term.set_graphics(Box::new(graphics));
    let term = Arc::new(FairMutex::new(term));
    let wake = Arc::new(
        Wake::new().map_err(|error| anyhow::anyhow!("pty {pid}: no wake for resets: {error}"))?,
    );
    let tapped = Tapped::new(raw, sender, pid, wake.clone()).started(shell);
    #[cfg(unix)]
    let tapped = tapped.holding(
        master.try_clone().map_err(|error| {
            anyhow::anyhow!("pty {pid}: no copy of the master for the tap: {error}")
        })?,
        login,
    );
    let event_loop = EventLoop::new(term.clone(), listener, tapped, true, false)?;
    let notifier = Notifier(event_loop.channel());
    event_loop.spawn();
    Ok((
        Pty {
            term,
            pid,
            quote,
            graphics: shared,
            wake,
            notifier,
            #[cfg(unix)]
            master,
            #[cfg(target_os = "macos")]
            login,
            #[cfg(windows)]
            launcher: None,
        },
        events,
    ))
}

#[cfg(unix)]
fn start(launch: &Launch, env: HashMap<String, String>, size: WindowSize) -> std::io::Result<Raw> {
    super::unix::spawn(launch.program.as_ref(), &launch.cwd, &env, size)
}

#[cfg(windows)]
fn start(launch: &Launch, env: HashMap<String, String>, size: WindowSize) -> std::io::Result<Raw> {
    let options = tty::Options {
        shell: launch.program.clone().map(|(program, args)| {
            // alacritty puts the program into the command line as it is, and Windows reads the first word of it, so a path with a space needs its quotes.
            let program = if program.contains(' ') {
                format!("\"{program}\"")
            } else {
                program
            };
            tty::Shell::new(program, args)
        }),
        working_directory: Some(launch.cwd.clone()),
        drain_on_exit: true,
        env,
        escape_args: true,
    };
    #[cfg(test)]
    beside_test()?;
    let pty = tty::new(&options, size, 0)?;
    let dll = conpty()?;
    log::info!("pty: ConPTY is {}", dll.display());
    Ok(pty)
}

/// A test runs from a folder of its own; ConPTY goes beside it once.
#[cfg(all(windows, test))]
pub(crate) fn beside_test() -> std::io::Result<()> {
    static COPIED: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    COPIED
        .get_or_init(|| {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let folder = exe
                .parent()
                .ok_or_else(|| format!("pty: {} lies in no folder", exe.display()))?;
            place(std::path::Path::new(env!("ELY_CONPTY")), folder)
        })
        .clone()
        .map_err(std::io::Error::other)
}

/// Puts ConPTY's files from `from` in `folder`; one already there with the same bytes is kept, as a host an earlier run left may still run it.
#[cfg(all(windows, test))]
fn place(from: &std::path::Path, folder: &std::path::Path) -> Result<(), String> {
    for file in ["conpty.dll", "OpenConsole.exe", "OpenConsoleProxy.dll"] {
        let (from, to) = (from.join(file), folder.join(file));
        let wanted =
            std::fs::read(&from).map_err(|e| format!("pty: {} unread: {e}", from.display()))?;
        match std::fs::read(&to) {
            Ok(there) if there == wanted => {
                log::info!("pty: {} kept, the same as {}", to.display(), from.display());
                continue;
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(format!(
                    "pty: {} unread: {e}; held by: {}",
                    to.display(),
                    named(&to)
                ));
            }
        }
        std::fs::copy(&from, &to).map_err(|e| {
            format!(
                "pty: {} not copied beside the test: {e}; held by: {}",
                from.display(),
                named(&to)
            )
        })?;
        log::info!("pty: {} copied to {}", from.display(), to.display());
    }
    Ok(())
}

/// The processes holding `file`, or why they are unread, for an error.
#[cfg(all(windows, test))]
fn named(file: &std::path::Path) -> String {
    holders::holders(file).map_or_else(
        |why| format!("its holders unread: {why}"),
        |held| {
            held.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        },
    )
}

/// The `conpty.dll` alacritty loaded; it must be the bundled one.
#[cfg(windows)]
fn conpty() -> std::io::Result<PathBuf> {
    use std::{io, os::windows::ffi::OsStringExt};
    use windows_sys::{
        Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW},
        w,
    };
    // SAFETY: a module name, no ownership taken.
    let module = unsafe { GetModuleHandleW(w!("conpty.dll")) };
    if module.is_null() {
        return Err(io::Error::other(
            "pty: Windows' own conhost runs the session; no conpty.dll loaded",
        ));
    }
    let mut name = [0u16; 32768];
    // SAFETY: the buffer's length bounds the write.
    let n = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
    if n == 0 {
        return Err(io::Error::last_os_error());
    }
    let loaded = PathBuf::from(std::ffi::OsString::from_wide(&name[..n]));
    let beside = std::env::current_exe()?.with_file_name("conpty.dll");
    if loaded.canonicalize()? != beside.canonicalize()? {
        return Err(io::Error::other(format!(
            "pty: conpty.dll came from {}, not {}",
            loaded.display(),
            beside.display()
        )));
    }
    let console = loaded.with_file_name("OpenConsole.exe");
    if !console.is_file() {
        return Err(io::Error::other(format!(
            "pty: no {} beside conpty.dll",
            console.display()
        )));
    }
    Ok(loaded)
}

impl Pty {
    /// Its kitty graphics, locked after the term, as the parser.
    pub fn graphics(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.graphics.lock().expect("graphics: a holder panicked")
    }

    /// Sends bytes to the program, as typing does.
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        self.notifier.notify(bytes);
    }

    /// Fits the grid and tells the program its new size; both get the same counts.
    pub fn resize(&mut self, (columns, lines): (usize, usize), cell: (u16, u16)) {
        let size = fit(columns, lines, cell);
        let mut term = self.term.lock();
        let kept = super::prompts::keep(&mut term, size.num_cols.into());
        term.resize(TermSize::new(size.num_cols.into(), size.num_lines.into()));
        if let Some(kept) = kept {
            super::prompts::restore(&mut term, kept);
        }
        drop(term);
        self.notifier.on_resize(size);
    }

    /// Asks ConPTY to clear its own screen and history, keeping the cursor's row.
    #[cfg(windows)]
    pub fn clear(&self) {
        if self.notifier.0.send(Msg::Clear).is_err() {
            log::error!(
                "pty {}: the event loop had stopped; ConPTY not cleared",
                self.pid
            );
        }
    }
}

#[cfg(unix)]
impl Pty {
    /// The foreground process group; none once none holds the terminal.
    pub fn foreground(&self) -> std::io::Result<Option<i32>> {
        super::unix::foreground(&self.master)
    }
}

#[cfg(all(test, unix))]
impl Pty {
    /// Whether the program reads raw keys, canonical mode off.
    pub(crate) fn reads_keys(&self) -> bool {
        use rustix_openpty::rustix::termios::{LocalModes, tcgetattr};
        let modes = tcgetattr(&self.master).expect("the pty's modes");
        !modes.local_modes.contains(LocalModes::ICANON)
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        if self.notifier.0.send(Msg::Shutdown).is_err() {
            log::debug!("pty {}: the event loop had already stopped", self.pid);
        } else {
            log::info!("pty {}: closing", self.pid);
        }
    }
}

#[cfg(unix)]
fn child_id(pty: &Raw) -> anyhow::Result<u32> {
    Ok(pty.id())
}

#[cfg(windows)]
fn child_id(pty: &Raw) -> anyhow::Result<u32> {
    pty.child_watcher()
        .pid()
        .map(u32::from)
        .ok_or_else(|| anyhow::anyhow!("pty: Windows gave the program no id"))
}

/// A pty's size, at least 2 by 1; counts past what the kernel holds are cut and logged.
pub fn fit(columns: usize, lines: usize, cell: (u16, u16)) -> WindowSize {
    let cells = |count: usize, side: u16| {
        let most = (i16::MAX as u16).min(u16::MAX / side.max(1));
        let kept = u16::try_from(count).unwrap_or(u16::MAX).min(most);
        if usize::from(kept) < count {
            log::error!("pty: {count} cells of {side} px pass what a pty holds; {kept} kept");
        }
        kept
    };
    WindowSize {
        num_lines: cells(lines.max(1), cell.1),
        num_cols: cells(columns.max(2), cell.0),
        cell_width: cell.0,
        cell_height: cell.1,
    }
}

#[cfg(all(test, unix))]
mod resets;
#[cfg(all(test, unix))]
mod tests;

#[cfg(all(test, windows))]
pub(crate) mod holders;
#[cfg(all(test, windows))]
mod through_conpty;

#[cfg(test)]
mod scrollback {
    use alacritty_terminal::{event::VoidListener, grid::Dimensions, vte::ansi::Processor};

    use super::*;

    #[test]
    fn the_setting_caps_history_and_a_change_trims_it() {
        let settings = Settings {
            scrollback: 5,
            ..Settings::default()
        };
        let mut term = Term::new(config(&settings), &TermSize::new(10, 3), VoidListener);
        let mut parser: Processor = Processor::new();
        let lines: String = (1..=20).map(|line| format!("{line}\r\n")).collect();
        parser.advance(&mut term, lines.as_bytes());
        assert_eq!(term.grid().history_size(), 5);
        term.set_options(config(&Settings {
            scrollback: 2,
            ..settings
        }));
        assert_eq!(term.grid().history_size(), 2);
    }
}
