//! The door other programs ask a running ELYTerminal through: a loopback port and a token only the user reads.

use std::{
    ffi::OsStr,
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, bail, ensure};
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{App, Global};
use serde::{Deserialize, Serialize};

use crate::{settings::SettingsStore, workspace::Workspace};

/// The file beside the settings that names the door's port and token.
const FILE: &str = "control";

pub const USAGE: &str = "usage: elyterminal ctl sessions
       elyterminal ctl new [FOLDER]
       elyterminal ctl read SESSION [LINES]
       elyterminal ctl send SESSION TEXT
       elyterminal ctl key SESSION KEY...
sessions lists each session: its number, * for the one shown, its title and its folder.
new opens a session, in FOLDER when given, shows it, and prints its number.
read prints the last LINES rows SESSION holds, counted as the grid holds them, its screen without a count. A line wrapped at the pane's edge prints as one line.
send types TEXT and Enter. key presses each KEY, such as enter, up, ctrl-c or shift-tab.
ELYTerminal must be running with Settings › General › Advanced › Command line control on.";

/// How long a caller may take to ask, and the app to answer.
const PATIENCE: Duration = Duration::from_secs(5);
const ANSWERING: Duration = Duration::from_secs(10);
/// The longest request or answer, in bytes.
const LONGEST: usize = 1 << 20;
/// What a request hears once its door shut.
const SHUT: &str = "the door has shut";
/// What a request hears once its time is up.
const LATE: &str = "the app did not answer in time";

#[derive(Serialize, Deserialize)]
struct Request {
    token: String,
    words: Vec<String>,
    /// When the caller asked, in milliseconds since 1970; an older `ctl` names none.
    #[serde(default)]
    asked: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Reply {
    Ok(String),
    Error(String),
}

/// A request and where its answer goes.
struct Ask {
    words: Vec<String>,
    answer: mpsc::Sender<Reply>,
    /// Set by whichever comes first: the app beginning a `new`, or its caller giving up.
    taken: Arc<AtomicBool>,
}

/// The open door; dropping it shuts it.
struct Door {
    open: Arc<AtomicBool>,
    port: u16,
    file: PathBuf,
    /// What the file held as this door opened.
    named: String,
}

impl Drop for Door {
    fn drop(&mut self) {
        self.open.store(false, Ordering::SeqCst);
        leave(&self.file, &self.named);
        // A last caller wakes the listener, which then ends.
        if let Err(error) = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port)) {
            log::debug!("control: the listener had gone: {error}");
        }
        log::info!("control: the door on port {} shut", self.port);
    }
}

/// Removes the door's file unless another copy named its own door there since.
fn leave(file: &Path, named: &str) {
    match fs::read_to_string(file) {
        Ok(held) if held != named => {
            log::info!(
                "control: {} names another copy's door and stays",
                file.display()
            );
        }
        Ok(_) => {
            if let Err(error) = fs::remove_file(file) {
                log::error!("control: {} stays: {error}", file.display());
            }
        }
        Err(error) => log::error!("control: {} did not read: {error}", file.display()),
    }
}

/// The door while the settings want it.
struct Control(Option<Door>);

impl Global for Control {}

/// Opens the door while the settings ask for it, and shuts it when they stop.
pub fn start(cx: &mut App) {
    cx.set_global(Control(None));
    sync(cx);
    cx.observe_global::<SettingsStore>(sync).detach();
    // The file names a port nothing answers once the app is gone.
    cx.on_app_quit(|cx| {
        cx.set_global(Control(None));
        async {}
    })
    .detach();
}

fn sync(cx: &mut App) {
    let wanted = SettingsStore::get(cx).control;
    if wanted == cx.global::<Control>().0.is_some() {
        return;
    }
    let door = if wanted {
        match open(cx) {
            Ok(door) => Some(door),
            Err(error) => return log::error!("control: the door did not open: {error:#}"),
        }
    } else {
        None
    };
    cx.set_global(Control(door));
}

/// The folder the settings and the door's file live in.
fn folder() -> anyhow::Result<PathBuf> {
    let config = dirs::config_dir().context("control: the platform names no config folder")?;
    Ok(config.join("ELYTerminal"))
}

fn open(cx: &mut App) -> anyhow::Result<Door> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).context("no loopback port")?;
    let port = listener.local_addr()?.port();
    let mut token = [0; 32];
    getrandom::fill(&mut token).map_err(|error| anyhow::anyhow!("no random token: {error}"))?;
    let token: String = token.iter().map(|byte| format!("{byte:02x}")).collect();
    let file = folder()?.join(FILE);
    let named = format!("{port} {token}\n");
    write_private(&file, &named)?;
    let open = Arc::new(AtomicBool::new(true));
    let (asks, asked) = unbounded::<Ask>();
    let (serving, answering) = (open.clone(), open.clone());
    thread::Builder::new()
        .name("control door".into())
        .spawn(move || serve(listener, &token, &serving, &asks))
        .context("no thread for the door")?;
    crate::app::after_start(asked, "control", cx, async move |ask: Ask, cx| {
        if !runs(&ask) {
            return log::warn!("control: the caller of a new session left, so none opens");
        }
        // A request that waited while the door shut runs nothing.
        let reply = if !answering.load(Ordering::SeqCst) {
            Reply::Error(SHUT.into())
        } else {
            match cx.update(|cx| answer(&ask.words, cx)) {
                Ok(text) => Reply::Ok(text),
                Err(error) => Reply::Error(format!("{error:#}")),
            }
        };
        if ask.answer.send(reply).is_err() {
            log::warn!("control: a caller left before its answer");
        }
    });
    log::info!(
        "control: the door is open on port {port}, named in {}",
        file.display()
    );
    Ok(Door {
        open,
        port,
        file,
        named,
    })
}

/// Writes `text` where only the user reads it, whole or not at all, making its folder.
fn write_private(file: &Path, text: &str) -> anyhow::Result<()> {
    let folder = file.parent().context("the door's file lies in no folder")?;
    fs::create_dir_all(folder).with_context(|| format!("cannot create {}", folder.display()))?;
    let fresh = file.with_extension("new");
    match fs::remove_file(&fresh) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(error).with_context(|| format!("{} is in the way", fresh.display()));
        }
        _ => {}
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut written = options
        .open(&fresh)
        .with_context(|| format!("cannot create {}", fresh.display()))?;
    written.write_all(text.as_bytes())?;
    fs::rename(&fresh, file).with_context(|| format!("cannot name {}", file.display()))
}

/// Answers each caller in turn until the door shuts.
fn serve(listener: TcpListener, token: &str, open: &AtomicBool, asks: &UnboundedSender<Ask>) {
    for stream in listener.incoming() {
        if !open.load(Ordering::SeqCst) {
            break;
        }
        let served = stream
            .context("a caller did not connect")
            // The caller reads for ANSWERING and PATIENCE, so half of PATIENCE leaves time to write.
            .and_then(|stream| serve_one(&stream, token, open, asks, (ANSWERING, PATIENCE / 2)));
        if let Err(error) = served {
            log::warn!("control: a request failed: {error:#}");
        }
    }
}

fn serve_one(
    stream: &TcpStream,
    token: &str,
    open: &AtomicBool,
    asks: &UnboundedSender<Ask>,
    (within, begun): (Duration, Duration),
) -> anyhow::Result<()> {
    stream.set_write_timeout(Some(PATIENCE))?;
    let request: Request = read_line(stream, PATIENCE)?;
    let reply = if !open.load(Ordering::SeqCst) {
        log::warn!("control: a request came as the door shut and runs nothing");
        Reply::Error(SHUT.into())
    } else if same(request.token.as_bytes(), token.as_bytes()) {
        let verb = request.words.first().map_or("nothing", String::as_str);
        log::info!("control: asked to {verb}, {} words", request.words.len());
        let left = millis()
            .map_err(|error| Reply::Error(format!("{error:#}")))
            .and_then(|now| left(request.asked, now, within));
        match left {
            Err(reply) => {
                log::warn!("control: a request to {verb} runs nothing: {reply:?}");
                reply
            }
            Ok(within) => {
                let (answer, answered) = mpsc::channel();
                let taken = Arc::new(AtomicBool::new(false));
                let ask = Ask {
                    words: request.words,
                    answer,
                    taken: taken.clone(),
                };
                match asks.unbounded_send(ask) {
                    Ok(()) => awaited(&answered, &taken, within, begun),
                    Err(_) => {
                        log::warn!("control: the app is quitting and runs nothing");
                        Reply::Error("the app is quitting".into())
                    }
                }
            }
        }
    } else {
        log::warn!("control: a caller without the token was refused");
        Reply::Error("the token is not this door's".into())
    };
    write_line(stream, &reply)
}

/// The system clock in milliseconds since 1970, which a caller and its door on one computer share.
fn millis() -> anyhow::Result<u64> {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("the system clock reads before 1970")?;
    Ok(u64::try_from(since.as_millis())?)
}

/// What is left of `within` for a request asked at `asked` when the clock reads `now`, both in milliseconds since 1970; else what its caller hears.
fn left(asked: Option<u64>, now: u64, within: Duration) -> Result<Duration, Reply> {
    let asked =
        asked.ok_or_else(|| Reply::Error("the request names no time it was asked".into()))?;
    if asked > now {
        return Err(Reply::Error(
            "the request was asked at a time still to come".into(),
        ));
    }
    (Duration::from_millis(asked) + within)
        .checked_sub(Duration::from_millis(now))
        .filter(|left| !left.is_zero())
        .ok_or_else(|| Reply::Error(LATE.into()))
}

/// The app's answer within `within`, or within `begun` more for a `new` the app already began; else what the caller is told.
fn awaited(
    answered: &mpsc::Receiver<Reply>,
    taken: &AtomicBool,
    within: Duration,
    begun: Duration,
) -> Reply {
    let told = match answered.recv_timeout(within) {
        Ok(reply) => return reply,
        Err(_) if taken.swap(true, Ordering::SeqCst) => match answered.recv_timeout(begun) {
            Ok(reply) => return reply,
            Err(_) => "a session may have opened; the app did not answer in time",
        },
        Err(_) => LATE,
    };
    log::warn!("control: {told}");
    Reply::Error(told.into())
}

/// Whether the app runs `ask`: a `new` only while its caller still waits.
fn runs(ask: &Ask) -> bool {
    ask.words.first().is_none_or(|verb| verb != "new") || !ask.taken.swap(true, Ordering::SeqCst)
}

/// Whether two tokens match, in time that tells nothing of where they differ.
fn same(given: &[u8], held: &[u8]) -> bool {
    given.len() == held.len()
        && given
            .iter()
            .zip(held)
            .fold(0, |differ, (a, b)| differ | (a ^ b))
            == 0
}

/// Reads one line, whole within `within` however slowly its bytes come.
fn read_line<T: serde::de::DeserializeOwned>(
    mut stream: &TcpStream,
    within: Duration,
) -> anyhow::Result<T> {
    let deadline = Instant::now() + within;
    let (mut line, mut chunk) = (Vec::new(), [0; 4096]);
    let end = loop {
        let end = line.iter().position(|byte| *byte == b'\n');
        // The bound counts the line with its newline.
        ensure!(
            end.unwrap_or(line.len()) < LONGEST,
            "the line is over {LONGEST} bytes"
        );
        if let Some(end) = end {
            break end;
        }
        let left = deadline
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
            .with_context(|| format!("the line took over {within:?}"))?;
        stream.set_read_timeout(Some(left))?;
        let read = stream.read(&mut chunk).context("the line did not arrive")?;
        ensure!(read > 0, "the line is cut");
        line.extend_from_slice(&chunk[..read]);
    };
    serde_json::from_slice(&line[..end]).context("the line is not what the door speaks")
}

fn write_line(mut stream: &TcpStream, value: &impl Serialize) -> anyhow::Result<()> {
    let mut line = serde_json::to_string(value)?;
    line.push('\n');
    stream
        .write_all(line.as_bytes())
        .context("the line did not leave")
}

/// What the main window answers to `words`.
fn answer(words: &[String], cx: &mut App) -> anyhow::Result<String> {
    let window = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<Workspace>())
        .context("no terminal window is open")?;
    window.update(cx, |workspace, window, cx| {
        workspace.asked(words, window, cx)
    })?
}

/// `elyterminal ctl …` asks the running copy and prints its answer; the exit code, none for any other command line.
pub fn command_line() -> Option<i32> {
    // A folder's name may hold any bytes, so only `ctl`'s words must be text.
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new("ctl")) {
        return None;
    }
    #[cfg(windows)]
    console();
    let words: Result<Vec<String>, _> = args.map(|word| word.into_string()).collect();
    let asked = match words {
        Ok(words) => from_here(words, std::path::absolute).and_then(|words| ask(&words)),
        Err(word) => Err(anyhow::anyhow!("{word:?} is not UTF-8")),
    };
    Some(match asked {
        Ok(text) => {
            print!("{text}");
            0
        }
        Err(error) => {
            eprintln!("elyterminal: {error:#}");
            1
        }
    })
}

/// `new`'s FOLDER made absolute by `absolute` against the caller's folder, which the app's is not.
fn from_here(
    mut words: Vec<String>,
    absolute: impl FnOnce(PathBuf) -> std::io::Result<PathBuf>,
) -> anyhow::Result<Vec<String>> {
    if let [verb, folder] = words.as_mut_slice()
        && verb == "new"
    {
        *folder = absolute(PathBuf::from(&*folder))
            .with_context(|| format!("cannot make {folder:?} absolute"))?
            .into_os_string()
            .into_string()
            .map_err(|path| anyhow::anyhow!("{path:?} is not UTF-8"))?;
    }
    Ok(words)
}

/// `folder` as asked, failing unless it is an existing folder.
pub fn existing(folder: &str) -> anyhow::Result<PathBuf> {
    folder_in(folder, fs::metadata(folder).map(|meta| meta.is_dir()))
}

/// `folder` as asked, given whether it is a folder or why that could not be read.
fn folder_in(folder: &str, is_dir: std::io::Result<bool>) -> anyhow::Result<PathBuf> {
    match is_dir {
        Ok(true) => Ok(PathBuf::from(folder)),
        Ok(false) => bail!("{folder} is not a folder"),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            bail!("{folder} is not a folder")
        }
        Err(error) => Err(error).with_context(|| format!("cannot read {folder}")),
    }
}

/// A release build is a window program: with no output to write to, it borrows the console it was started from.
#[cfg(windows)]
fn console() {
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE},
    };
    let out = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    // A pipe or a file already takes the output; a console would take it away.
    if out.is_null() || out == INVALID_HANDLE_VALUE {
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

fn ask(words: &[String]) -> anyhow::Result<String> {
    ensure!(!words.is_empty(), "no command\n{USAGE}");
    let file = folder()?.join(FILE);
    let named = match fs::read_to_string(&file) {
        Ok(named) => named,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => bail!(
            "no door at {}: ELYTerminal is not running, or Settings › General › Advanced › Command line control is off",
            file.display()
        ),
        Err(error) => return Err(error).with_context(|| format!("cannot read {}", file.display())),
    };
    let (port, token) = named
        .trim_end()
        .split_once(' ')
        .with_context(|| format!("{} names no port and token", file.display()))?;
    let port: u16 = port
        .parse()
        .with_context(|| format!("{} names no port", file.display()))?;
    let asked = millis()?;
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .with_context(|| format!("nothing listens on port {port}; is ELYTerminal running?"))?;
    let request = Request {
        token: token.to_string(),
        words: words.to_vec(),
        asked: Some(asked),
    };
    write_line(&stream, &request)?;
    match read_line(&stream, ANSWERING + PATIENCE)? {
        Reply::Ok(text) => Ok(text),
        Reply::Error(why) => bail!("{why}"),
    }
}

#[cfg(test)]
mod tests;
