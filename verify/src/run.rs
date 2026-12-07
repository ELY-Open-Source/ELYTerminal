//! The real run: the app with a data folder of its own under `target`, driven through its `ctl` door.

use std::{
    env::{self, consts::EXE_SUFFIX},
    fs, io,
    path::{Path, PathBuf},
    process::{self, Child, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use regex::Regex;

use crate::interrupt;

const POLL: Duration = Duration::from_millis(200);

struct Run {
    bin: PathBuf,
    home: PathBuf,
    config: PathBuf,
    log: PathBuf,
    app: Option<Child>,
}

/// Starts BINARY, by default the release build, and proves a window, a shell and a marker back from the PTY.
pub fn real_run(binary: Option<PathBuf>) -> Result<(), String> {
    let bin = binary.unwrap_or_else(|| {
        Path::new("target")
            .join("release")
            .join(format!("elyterminal{EXE_SUFFIX}"))
    });
    if !bin.is_file() {
        return Err(format!("no binary at {}", bin.display()));
    }
    let target = env::current_dir()
        .map_err(|error| format!("could not read the current folder: {error}"))?
        .join("target");
    fs::create_dir_all(&target)
        .map_err(|error| format!("could not make {}: {error}", target.display()))?;
    let home = target.join(format!("verify-run.{}-{}", process::id(), now().as_nanos()));
    fs::create_dir(&home).map_err(|error| format!("could not make {}: {error}", home.display()))?;
    let mut run = Run::new(bin, home);
    let walked = run.walk();
    let cleaned = run.clean();
    match (walked, cleaned) {
        (Err(walk), Err(clean)) => Err(format!("{walk}\nverify: and cleaning up: {clean}")),
        (walked, cleaned) => walked.and(cleaned),
    }
}

fn now() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is past 1970")
}

/// The app's config folder under a home, as `dirs` names it.
fn config_in(home: &Path) -> PathBuf {
    if cfg!(windows) {
        home.join("AppData").join("Roaming").join("ELYTerminal")
    } else if cfg!(target_os = "macos") {
        home.join("Library")
            .join("Application Support")
            .join("ELYTerminal")
    } else {
        home.join(".config").join("ELYTerminal")
    }
}

impl Run {
    fn new(bin: PathBuf, home: PathBuf) -> Self {
        Run {
            bin,
            config: config_in(&home),
            log: home.join("log"),
            home,
            app: None,
        }
    }

    fn start(&mut self, mut command: Command) -> Result<(), String> {
        let app = command
            .spawn()
            .map_err(|error| format!("could not start {}: {error}", self.bin.display()))?;
        println!(
            "verify: started {} ({}) with its data in {}",
            self.bin.display(),
            app.id(),
            self.home.display()
        );
        self.app = Some(app);
        Ok(())
    }

    /// The run's own home for the app and its `ctl`.
    fn command(&self) -> Command {
        let mut command = Command::new(&self.bin);
        let roaming = self.home.join("AppData").join("Roaming");
        let local = self.home.join("AppData").join("Local");
        command
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("APPDATA", roaming)
            .env("LOCALAPPDATA", local)
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_DATA_HOME")
            .env_remove("XDG_CACHE_HOME")
            .env_remove("XDG_STATE_HOME")
            .stdin(Stdio::null());
        command
    }

    fn ctl(&self, args: &[&str]) -> Result<String, String> {
        let output = self
            .command()
            .arg("ctl")
            .args(args)
            .output()
            .map_err(|error| format!("could not start `ctl {}`: {error}", args.join(" ")))?;
        if !output.status.success() {
            return Err(format!(
                "`ctl {}` exited with {}: {}",
                args.join(" "),
                output.status,
                String::from_utf8_lossy(&output.stderr).trim_end()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).replace('\r', ""))
    }

    fn read_log(&self) -> Result<String, String> {
        fs::read(&self.log)
            .map(|bytes| String::from_utf8_lossy(&bytes).replace('\r', ""))
            .map_err(|error| format!("could not read {}: {error}", self.log.display()))
    }

    /// Waits up to `within` until `done` holds, failing at once if the app left or refused to start.
    fn wait_for(
        &mut self,
        within: u64,
        what: &str,
        mut done: impl FnMut(&Self) -> Result<bool, String>,
    ) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(within);
        while !done(self)? {
            interrupt::check()?;
            let app = self.app.as_mut().expect("the app was started");
            if let Some(status) = app
                .try_wait()
                .map_err(|error| format!("could not ask after the app: {error}"))?
            {
                self.app = None;
                return Err(format!(
                    "the app exited with {status}; its log:\n{}",
                    self.read_log()?
                ));
            }
            let log = self.read_log()?;
            if log.contains("ERROR elyterminal::app::refused") {
                return Err(format!("the app refused to start:\n{log}"));
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "no {what} in {within} seconds; the app's log:\n{log}"
                ));
            }
            thread::sleep(POLL);
        }
        Ok(())
    }

    fn walk(&mut self) -> Result<(), String> {
        fs::create_dir_all(&self.config)
            .map_err(|error| format!("could not make {}: {error}", self.config.display()))?;
        let settings = self.config.join("settings.json");
        fs::write(
            &settings,
            "{ \"control\": true, \"restore_sessions\": false, \"check_updates\": false }\n",
        )
        .map_err(|error| format!("could not write {}: {error}", settings.display()))?;
        let log = fs::File::create(&self.log)
            .map_err(|error| format!("could not make {}: {error}", self.log.display()))?;
        let err = log
            .try_clone()
            .map_err(|error| format!("could not share {}: {error}", self.log.display()))?;
        let mut command = self.command();
        command
            .arg(&self.home)
            .env("RUST_LOG", "elyterminal=info")
            .stdout(log)
            .stderr(err);
        self.start(command)?;

        let window = "app: main window open at";
        self.wait_for(60, "window", |run| Ok(run.read_log()?.contains(window)))?;
        let log = self.read_log()?;
        let line = log
            .lines()
            .find_map(|line| line.find(window).map(|at| &line[at..]));
        println!("verify: a window opened: {}", line.unwrap_or_default());

        let control = self.config.join("control");
        self.wait_for(30, "control file", |_| {
            Ok(fs::metadata(&control).is_ok_and(|meta| meta.len() > 0))
        })?;
        let sessions = self.ctl(&["sessions"])?;
        let pid = sessions
            .lines()
            .find_map(|line| {
                let mut fields = line.split('\t');
                let pid = fields.next()?;
                (fields.next() == Some("*")).then(|| pid.to_owned())
            })
            .ok_or_else(|| format!("no session is shown: {sessions}"))?;
        let started = format!("pty {pid}: started");
        let log = self.read_log()?;
        if !log.contains(&started) {
            return Err(format!("the log names no shell {pid}:\n{log}"));
        }
        println!("verify: a shell spawned, pid {pid}");

        let integration = Regex::new("shell integration: .* as [^ ]+$").expect("a valid pattern");
        let mut shell = None;
        for line in log.lines() {
            if line.contains(&started) {
                break;
            }
            if integration.is_match(line) {
                shell = line.split_whitespace().last();
            }
        }
        let stamp = format!("{}-{}", process::id(), now().as_secs());
        let marker = format!("verify-{stamp}");
        // Each form makes the shell join its halves, so only its output holds the marker.
        let typed = match shell {
            Some(
                "pwsh" | "powershell" | "bash" | "zsh" | "fish" | "sh" | "dash" | "ksh" | "mksh",
            ) => {
                format!("echo ver''ify-{stamp}")
            }
            Some("cmd") => format!("echo ver^ify-{stamp}"),
            _ => {
                return Err(format!(
                    "session {pid} runs {}, for which verify types no marker",
                    shell.unwrap_or("a program the log does not name")
                ));
            }
        };
        println!("verify: session {pid} runs {}", shell.unwrap_or_default());
        self.ctl(&["send", &pid, &typed])?;
        // `ctl read` joins a soft-wrapped line, so the marker is a whole line only where the shell printed it.
        self.wait_for(30, "marker back from the PTY", |run| {
            Ok(run
                .ctl(&["read", &pid])?
                .lines()
                .any(|line| line.trim_end() == marker))
        })?;
        println!("verify: the marker {marker} came back from the PTY");
        Ok(())
    }

    /// Stops the app and removes the data folder; only an app ended by verify's kill passes.
    fn clean(&mut self) -> Result<(), String> {
        let mut failures = Vec::new();
        if let Some(mut app) = self.app.take() {
            let pid = app.id();
            match app.try_wait() {
                Ok(Some(status)) => failures.push(format!(
                    "the app ({pid}) had left by itself with {status} before verify's kill"
                )),
                Err(error) => {
                    failures.push(format!("could not ask after the app ({pid}): {error}"))
                }
                Ok(None) => stop(&mut app, &mut failures),
            }
        }
        if let Err(error) = fs::remove_dir_all(&self.home) {
            failures.push(format!(
                "the data folder {} stays: {error}",
                self.home.display()
            ));
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    }
}

/// Kills the app and waits for it; only a status that verify's kill gives passes.
fn stop(app: &mut Child, failures: &mut Vec<String>) {
    let pid = app.id();
    match kill(app) {
        Ok(None) => {}
        Ok(Some(status)) => {
            failures.push(format!(
                "the app ({pid}) had left by itself with {status} before verify's kill"
            ));
            return;
        }
        Err(error) => failures.push(format!("the kill of the app ({pid}) failed: {error}")),
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match app.try_wait() {
            Ok(Some(status)) if killed(&status) => {
                println!("verify: the app ({pid}) stopped");
                break;
            }
            Ok(Some(status)) => {
                failures.push(format!(
                    "the app ({pid}) ended with {status}, not by verify's kill"
                ));
                break;
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            Ok(None) => {
                failures.push(format!(
                    "the app ({pid}) did not stop in 20 seconds after its kill and is left unwaited"
                ));
                break;
            }
            Err(error) => {
                failures.push(format!("could not ask after the app ({pid}): {error}"));
                break;
            }
        }
    }
}

/// The exit code of verify's kill on Windows, which no program gives by chance.
#[cfg(windows)]
const KILLED: u32 = u32::from_be_bytes(*b"vrfy");

/// Kills the app, or gives its status when it had already exited.
fn kill(app: &mut Child) -> io::Result<Option<process::ExitStatus>> {
    #[cfg(unix)]
    {
        app.kill().map(|()| None)
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::{
            Foundation::ERROR_ACCESS_DENIED, System::Threading::TerminateProcess,
        };
        // SAFETY: the handle is the child's own and stays open while `app` lives.
        if unsafe { TerminateProcess(app.as_raw_handle(), KILLED) } != 0 {
            return Ok(None);
        }
        let error = io::Error::last_os_error();
        // TerminateProcess refuses a process that has already terminated with this error.
        if error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32)
            && let Some(status) = app.try_wait()?
        {
            return Ok(Some(status));
        }
        Err(error)
    }
}

/// Whether the status is what verify's kill leaves: SIGKILL on Unix, its own code on Windows.
fn killed(status: &process::ExitStatus) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.signal() == Some(libc::SIGKILL)
    }
    #[cfg(windows)]
    {
        status.code() == Some(KILLED as i32)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::{
        env, fs,
        io::{self, BufRead, BufReader, Write},
        os::windows::io::AsRawHandle,
        path::Path,
        process::{self, Command, Stdio},
        thread,
    };

    use windows_sys::Win32::{Foundation::WAIT_OBJECT_0, System::Threading::WaitForSingleObject};

    use super::{Run, now, stop};

    const EXIT_ONE: &str = "VERIFY_TEST_EXIT_ONE";

    /// The test binary, run again with `EXIT_ONE`, is the app that exits 1 by itself.
    #[test]
    fn an_app_that_exits_1_just_before_the_kill_is_not_taken_as_killed() {
        if env::var_os(EXIT_ONE).is_some() {
            process::exit(1);
        }
        let mut app = Command::new(env::current_exe().expect("the test binary's path"))
            .args([
                "--exact",
                "run::tests::an_app_that_exits_1_just_before_the_kill_is_not_taken_as_killed",
            ])
            .env(EXIT_ONE, "1")
            .stdout(Stdio::null())
            .spawn()
            .expect("the test binary starts again");
        // SAFETY: the handle is the child's own and stays open while `app` lives.
        let waited = unsafe { WaitForSingleObject(app.as_raw_handle(), 30_000) };
        assert_eq!(
            waited, WAIT_OBJECT_0,
            "the fixture did not exit in 30 seconds"
        );
        let status = app.try_wait().expect("the fixture's status");
        assert_eq!(
            status.and_then(|status| status.code()),
            Some(1),
            "the fixture's exit"
        );
        let mut failures = Vec::new();
        stop(&mut app, &mut failures);
        assert!(
            failures
                .iter()
                .any(|failure| failure.contains("left by itself")),
            "{failures:?}"
        );
    }

    const LEAVE: &str = "VERIFY_TEST_LEAVE";
    const LEAVES: &str =
        "run::tests::the_data_folder_goes_when_the_app_left_by_itself_after_its_shell_started";

    /// The test binary, run again with `LEAVE`, is the app, then the shell it leaves in the data folder.
    #[test]
    fn the_data_folder_goes_when_the_app_left_by_itself_after_its_shell_started() {
        let exe = env::current_exe().expect("the test binary's path");
        match env::var(LEAVE).as_deref() {
            Ok("app") => {
                let mut shell = Command::new(&exe)
                    .args(["--exact", LEAVES])
                    .env(LEAVE, "shell")
                    .current_dir(env::var_os("USERPROFILE").expect("the run's home"))
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                    .expect("the shell starts");
                let started = BufReader::new(shell.stdout.take().expect("the shell's output"))
                    .lines()
                    .any(|line| line.expect("the shell's output") == "started");
                assert!(started, "the shell ended before it started");
                process::exit(1);
            }
            Ok("shell") => {
                writeln!(io::stdout(), "started").expect("the line to the app");
                loop {
                    thread::park();
                }
            }
            _ => {}
        }
        let home = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("target")
            .join(format!(
                "verify-run.test-{}-{}",
                process::id(),
                now().as_nanos()
            ));
        fs::create_dir_all(&home).expect("the data folder");
        let mut run = Run::new(exe, home.clone());
        fs::write(&run.log, "").expect("the log");
        let mut command = run.command();
        command
            .args(["--exact", LEAVES])
            .env(LEAVE, "app")
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        run.start(command).expect("the app starts");
        let walked = run.wait_for(30, "exit", |_| Ok(false));
        assert!(
            walked
                .as_ref()
                .is_err_and(|error| error.starts_with("the app exited with exit code: 1")),
            "{walked:?}"
        );
        let cleaned = run.clean();
        assert!(!home.exists(), "{} stays: {cleaned:?}", home.display());
        assert_eq!(cleaned, Ok(()));
    }
}
