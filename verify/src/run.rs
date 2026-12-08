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
    /// The job the app and every process it starts run in, so cleaning ends what the app left.
    #[cfg(windows)]
    job: Option<std::os::windows::io::OwnedHandle>,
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
    refuse_data(&bin)?;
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

/// Fails naming the `data` folder the app at `bin` would keep its settings in, beside its real file or its `.app` bundle.
/// Checked before the start, once the door answers and before cleaning; one that comes and goes between checks is unseen here, and `clean_start` reads the app's own choice.
fn refuse_data(bin: &Path) -> Result<(), String> {
    let real = fs::canonicalize(bin)
        .map_err(|error| format!("could not resolve {}: {error}", bin.display()))?;
    let mut folder = real
        .parent()
        .ok_or_else(|| format!("{} lies in no folder", real.display()))?;
    if folder.ends_with(Path::new("Contents").join("MacOS"))
        && let Some(bundle) = folder.parent().and_then(Path::parent)
        && bundle
            .extension()
            .is_some_and(|extension| extension == "app")
        && let Some(beside) = bundle.parent()
    {
        folder = beside;
    }
    let data = folder.join("data");
    match fs::metadata(&data) {
        Ok(_) => Err(format!(
            "{} lies beside {}, and the app would keep its settings there; the real run does not start",
            data.display(),
            bin.display()
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("could not read {}: {error}", data.display())),
    }
}

/// Fails unless the app's log says it took no `data` folder, the line it writes as it loads its settings; a log without either line is from a binary older than this check or not ELYTerminal's.
fn clean_start(log: &str) -> Result<(), String> {
    if log.contains("settings: no data folder beside the executable") {
        return Ok(());
    }
    match log
        .lines()
        .find(|line| line.contains("settings: keeping data in"))
    {
        Some(line) => Err(format!("the app took a data folder: {line}")),
        None => Err("the app's log does not say which folder it took, so it is older than this check or not ELYTerminal's, and the real run proves nothing about it".into()),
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
            #[cfg(windows)]
            job: None,
        }
    }

    fn start(&mut self, mut command: Command) -> Result<(), String> {
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            windows_sys::Win32::System::Threading::CREATE_SUSPENDED,
        );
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
        #[cfg(windows)]
        self.contain()?;
        Ok(())
    }

    /// Puts the suspended app in a job of its own, then lets it run.
    #[cfg(windows)]
    fn contain(&mut self) -> Result<(), String> {
        use std::os::windows::{
            io::{AsRawHandle, FromRawHandle, OwnedHandle},
            process::ChildExt,
        };
        use windows_sys::Win32::System::{
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            },
            Threading::ResumeThread,
        };
        let app = self.app.as_ref().expect("the app was started");
        let pid = app.id();
        // SAFETY: a job with no attributes and no name.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(format!(
                "could not make a job for the app ({pid}): {}",
                io::Error::last_os_error()
            ));
        }
        // SAFETY: the handle was just made and nothing else owns it.
        let job = unsafe { OwnedHandle::from_raw_handle(job) };
        if let Err(error) = limit_job(&job, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, 0) {
            return Err(format!(
                "could not make the app's ({pid}) job end its processes when verify lets go of it: {error}"
            ));
        }
        // SAFETY: both handles are open.
        if unsafe { AssignProcessToJobObject(job.as_raw_handle(), app.as_raw_handle()) } == 0 {
            return Err(format!(
                "could not put the app ({pid}) in its job: {}",
                io::Error::last_os_error()
            ));
        }
        self.job = Some(job);
        // SAFETY: the main thread's handle stays open while `app` lives.
        if unsafe { ResumeThread(app.main_thread_handle().as_raw_handle()) } == u32::MAX {
            return Err(format!(
                "could not let the app ({pid}) run: {}",
                io::Error::last_os_error()
            ));
        }
        Ok(())
    }

    /// Ends the app's job and waits until none of its processes runs, so none holds the data folder.
    #[cfg(windows)]
    fn end_job(&mut self, failures: &mut Vec<String>) {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::{
            Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
            System::{
                JobObjects::{
                    JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                    TerminateJobObject,
                },
                Threading::WaitForSingleObject,
            },
        };
        let Some(job) = self.job.take() else {
            return;
        };
        // No process joins the job from here on, so the listing below holds every member.
        if let Err(error) = limit_job(
            &job,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
            1,
        ) {
            failures.push(format!(
                "could not close the app's job to new processes: {error}"
            ));
        }
        let listed = job_pids(&job);
        let mut left = Vec::new();
        for &pid in listed.iter().flatten() {
            match open_member(&job, pid) {
                Ok(Some(handle)) => left.push((pid, handle)),
                Ok(None) => {}
                Err(error) => failures.push(error),
            }
        }
        // SAFETY: the job's handle is open.
        if unsafe { TerminateJobObject(job.as_raw_handle(), KILLED) } == 0 {
            failures.push(format!(
                "could not end the app's job: {}",
                io::Error::last_os_error()
            ));
            return;
        }
        if let Err(error) = listed {
            failures.push(error);
            return;
        }
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut ended = Vec::new();
        let mut alive = Vec::new();
        for (pid, handle) in &left {
            ended.push(*pid);
            let wait = deadline
                .saturating_duration_since(Instant::now())
                .as_millis() as u32;
            // SAFETY: the handle is open.
            match unsafe { WaitForSingleObject(handle.as_raw_handle(), wait) } {
                WAIT_OBJECT_0 => {}
                WAIT_TIMEOUT => alive.push(pid.to_string()),
                _ => failures.push(format!(
                    "could not wait for process {pid} in the app's job: {}",
                    io::Error::last_os_error()
                )),
            }
        }
        if !alive.is_empty() {
            failures.push(format!(
                "processes {} the app left did not end in 20 seconds after verify ended its job",
                alive.join(", ")
            ));
            return;
        }
        if !ended.is_empty() {
            let pids: Vec<String> = ended.iter().map(u32::to_string).collect();
            println!("verify: ended processes {} the app left", pids.join(", "));
        }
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
        clean_start(&log)?;

        let control = self.config.join("control");
        self.wait_for(30, "control file", |_| {
            Ok(fs::metadata(&control).is_ok_and(|meta| meta.len() > 0))
        })?;
        let sessions = self.ctl(&["sessions"])?;
        refuse_data(&self.bin)?;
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

        // The app, not only its caller, refuses a folder that is not one.
        let missing = self.home.join("missing");
        let asked = missing
            .to_str()
            .ok_or_else(|| format!("{} is not UTF-8", missing.display()))?;
        let output = self
            .command()
            .args(["ctl", "new", asked])
            .output()
            .map_err(|error| format!("could not start `ctl new {asked}`: {error}"))?;
        let heard = String::from_utf8_lossy(&output.stderr).replace('\r', "");
        if output.status.success()
            || heard.trim_end() != format!("elyterminal: {asked} is not a folder")
        {
            return Err(format!(
                "`ctl new {asked}` exited with {} saying: {}",
                output.status,
                heard.trim_end()
            ));
        }
        let numbers = |listed: &str| -> Vec<String> {
            let numbers = listed.lines().filter_map(|line| line.split('\t').next());
            numbers.map(str::to_owned).collect()
        };
        let after = self.ctl(&["sessions"])?;
        if numbers(&after) != numbers(&sessions) {
            return Err(format!("`ctl new {asked}` opened a session: {after}"));
        }
        println!("verify: `ctl new` refused the missing folder {asked} and opened nothing");
        Ok(())
    }

    /// Stops the app and removes the data folder; only an app ended by verify's kill passes.
    fn clean(&mut self) -> Result<(), String> {
        let mut failures = Vec::new();
        if let Err(error) = refuse_data(&self.bin) {
            failures.push(error);
        }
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
        #[cfg(windows)]
        self.end_job(&mut failures);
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

/// Sets the job's limits: `flags`, and `active` processes at most when they hold the active-process limit.
#[cfg(windows)]
fn limit_job(job: &std::os::windows::io::OwnedHandle, flags: u32, active: u32) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::{
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = flags;
    limits.BasicLimitInformation.ActiveProcessLimit = active;
    // SAFETY: the limits are the class's structure and their size is passed.
    let limited = unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )
    };
    if limited == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// The ids of every process in the job, the list sized by the job's own count.
#[cfg(windows)]
fn job_pids(job: &std::os::windows::io::OwnedHandle) -> Result<Vec<u32>, String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::{
        Foundation::ERROR_MORE_DATA,
        System::JobObjects::{
            JOBOBJECT_BASIC_PROCESS_ID_LIST, JobObjectBasicProcessIdList, QueryInformationJobObject,
        },
    };
    let head = size_of::<JOBOBJECT_BASIC_PROCESS_ID_LIST>() / size_of::<usize>() - 1;
    let mut room = 64;
    loop {
        let mut buffer = vec![0usize; head + room];
        // SAFETY: the buffer is aligned for the list, holds its counts and its size is passed.
        let queried = unsafe {
            QueryInformationJobObject(
                job.as_raw_handle(),
                JobObjectBasicProcessIdList,
                buffer.as_mut_ptr().cast(),
                size_of_val(buffer.as_slice()) as u32,
                std::ptr::null_mut(),
            )
        };
        let error = io::Error::last_os_error();
        // SAFETY: the buffer is at least the list's size and its counts lead it.
        let list = unsafe { &*buffer.as_ptr().cast::<JOBOBJECT_BASIC_PROCESS_ID_LIST>() };
        let assigned = list.NumberOfAssignedProcesses as usize;
        let listed = list.NumberOfProcessIdsInList as usize;
        if queried != 0 && listed >= assigned {
            return Ok(buffer[head..head + listed]
                .iter()
                .map(|&id| id as u32)
                .collect());
        }
        if queried == 0 && error.raw_os_error() != Some(ERROR_MORE_DATA as i32) {
            return Err(format!(
                "could not list the processes in the app's job: {error}"
            ));
        }
        room = assigned.max(room * 2);
    }
}

/// A handle to process `pid` while it is in the job, or none when it is not.
#[cfg(windows)]
fn open_member(
    job: &std::os::windows::io::OwnedHandle,
    pid: u32,
) -> Result<Option<std::os::windows::io::OwnedHandle>, String> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::{
        Foundation::ERROR_INVALID_PARAMETER,
        System::{
            JobObjects::IsProcessInJob,
            Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE},
        },
    };
    // SAFETY: a null handle is checked below.
    let handle = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if handle.is_null() {
        let error = io::Error::last_os_error();
        // OpenProcess gives this error for a pid that names no process, as one that has exited.
        if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
            return Ok(None);
        }
        return Err(format!(
            "could not open process {pid} in the app's job: {error}"
        ));
    }
    // SAFETY: the handle was just opened and nothing else owns it.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut member = 0;
    // SAFETY: both handles are open.
    if unsafe { IsProcessInJob(handle.as_raw_handle(), job.as_raw_handle(), &mut member) } == 0 {
        return Err(format!(
            "could not ask whether process {pid} is in the app's job: {}",
            io::Error::last_os_error()
        ));
    }
    Ok((member != 0).then_some(handle))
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

    use super::{Run, now, open_member, stop};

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
    const SHELLS: &str = "VERIFY_TEST_SHELLS";
    const TEST: &str = "VERIFY_TEST_NAME";
    const SPAWN: &str = "VERIFY_TEST_SPAWN";
    /// The children a spawning shell starts before it reports ready, every start required to succeed.
    const READY_CHILDREN: usize = 4;
    /// The most children a spawning shell starts in all.
    const CHILDREN: usize = 32;

    /// The test binary, run again with `LEAVE`, is the app, then the shells it leaves in the data folder.
    /// With `spawn` each shell starts `READY_CHILDREN` children there, reporting any error in place of ready,
    /// then more up to `CHILDREN`, stopping at the first error, which after ready cannot be told from cleaning's refusal, so the test claims nothing about it.
    fn leave(test: &str, shells: usize, spawn: bool) {
        let exe = env::current_exe().expect("the test binary's path");
        match env::var(LEAVE).as_deref() {
            Ok("app") => {
                let test = env::var(TEST).expect("the test's name");
                let count: usize = env::var(SHELLS)
                    .expect("the shells' count")
                    .parse()
                    .expect("a count");
                let mut shells: Vec<_> = (0..count)
                    .map(|_| {
                        Command::new(&exe)
                            .args(["--exact", &test])
                            .env(LEAVE, "shell")
                            .current_dir(env::var_os("USERPROFILE").expect("the run's home"))
                            .stdin(Stdio::null())
                            .stdout(Stdio::piped())
                            .stderr(Stdio::null())
                            .spawn()
                            .expect("a shell starts")
                    })
                    .collect();
                for shell in &mut shells {
                    let report = BufReader::new(shell.stdout.take().expect("the shell's output"))
                        .lines()
                        .map(|line| line.expect("the shell's output"))
                        .find(|line| line == "started" || line.starts_with("failed: "))
                        .expect("a shell ended before it started");
                    if report != "started" {
                        let home = env::var_os("USERPROFILE").expect("the run's home");
                        fs::write(
                            Path::new(&home).join("log"),
                            format!(
                                "a shell's child before ready {report}
"
                            ),
                        )
                        .expect("the log");
                        process::exit(2);
                    }
                }
                process::exit(1);
            }
            Ok("shell") => {
                let mut children = Vec::new();
                let start = || {
                    Command::new(&exe)
                        .args(["--exact", &env::var(TEST).expect("the test's name")])
                        .env_remove(SPAWN)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                };
                if env::var_os(SPAWN).is_some() {
                    for _ in 0..READY_CHILDREN {
                        match start() {
                            Ok(child) => children.push(child),
                            Err(error) => {
                                writeln!(io::stdout(), "failed: {error:?}")
                                    .expect("the line to the app");
                                process::exit(1);
                            }
                        }
                    }
                }
                writeln!(io::stdout(), "started").expect("the line to the app");
                if env::var_os(SPAWN).is_some() {
                    while children.len() < CHILDREN {
                        match start() {
                            Ok(child) => children.push(child),
                            Err(_) => break,
                        }
                    }
                }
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
            .args(["--exact", test])
            .env(LEAVE, "app")
            .env(TEST, test)
            .env(SHELLS, shells.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if spawn {
            command.env(SPAWN, "1");
        }
        let started = run.start(command);
        let walked = started.and_then(|()| run.wait_for(60, "exit", |_| Ok(false)));
        let cleaned = run.clean();
        assert!(!home.exists(), "{} stays: {cleaned:?}", home.display());
        assert!(
            walked
                .as_ref()
                .is_err_and(|error| error.starts_with("the app exited with exit code: 1")),
            "{walked:?}"
        );
        assert_eq!(cleaned, Ok(()));
    }

    #[test]
    fn the_data_folder_goes_when_the_app_left_by_itself_after_its_shell_started() {
        leave(
            "run::tests::the_data_folder_goes_when_the_app_left_by_itself_after_its_shell_started",
            1,
            false,
        );
    }

    /// More than the 64 ids a first listing of the job holds.
    #[test]
    fn the_data_folder_goes_when_the_app_left_70_shells() {
        leave(
            "run::tests::the_data_folder_goes_when_the_app_left_70_shells",
            70,
            false,
        );
    }

    /// A member that keeps starting children in the data folder while verify cleans.
    #[test]
    fn the_data_folder_goes_while_a_shell_keeps_starting_children() {
        leave(
            "run::tests::the_data_folder_goes_while_a_shell_keeps_starting_children",
            1,
            true,
        );
    }

    /// A pid that names no process, as one that exited before cleaning opened it, is no failure.
    #[test]
    fn a_process_gone_before_it_is_opened_is_not_a_member() {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::JobObjects::CreateJobObjectW;

        // SAFETY: a job with no attributes and no name.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        assert!(!job.is_null(), "{}", io::Error::last_os_error());
        // SAFETY: the handle was just made and nothing else owns it.
        let job = unsafe { OwnedHandle::from_raw_handle(job) };
        let opened = open_member(&job, u32::MAX - 3);
        assert!(matches!(opened, Ok(None)), "{:?}", opened.err());
    }
}

#[cfg(test)]
mod data_tests {
    use std::{fs, path::Path, process};

    use super::{clean_start, now, refuse_data};

    #[test]
    fn a_start_that_took_a_data_folder_is_not_a_clean_one() {
        let clean = "[INFO elyterminal::settings::store] settings: no data folder beside the executable; settings in a, shell integration in b
";
        assert_eq!(clean_start(clean), Ok(()));
        let portable = "[INFO elyterminal::settings::store] settings: keeping data in /x/data beside the executable
";
        let error = clean_start(portable).expect_err("a portable start");
        assert!(error.contains("/x/data"), "{error}");
        let older = "[INFO elyterminal::app] app: main window open at Bounds
";
        assert_eq!(
            clean_start(older),
            Err("the app's log does not say which folder it took, so it is older than this check or not ELYTerminal's, and the real run proves nothing about it".into())
        );
    }

    #[test]
    fn a_binary_with_a_data_folder_beside_it_or_its_bundle_is_refused_by_name() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("target")
            .join(format!(
                "verify-data.test-{}-{}",
                process::id(),
                now().as_nanos()
            ));
        let bundle = folder
            .join("ELYTerminal.app")
            .join("Contents")
            .join("MacOS");
        fs::create_dir_all(&bundle).expect("a folder");
        let loose = folder.join("elyterminal");
        let inside = bundle.join("elyterminal");
        for bin in [&loose, &inside] {
            fs::write(bin, "").expect("a binary");
            assert_eq!(refuse_data(bin), Ok(()));
        }
        fs::create_dir(folder.join("data")).expect("a data folder");
        for bin in [&loose, &inside] {
            let error = refuse_data(bin).expect_err("the data folder is the user's");
            assert!(error.contains("data"), "{error}");
            assert!(error.contains("verify-data.test-"), "{error}");
        }
        fs::remove_dir_all(&folder).expect("cleanup");
    }
}
