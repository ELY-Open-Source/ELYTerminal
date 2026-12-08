use futures::StreamExt as _;

use super::*;

#[test]
fn tokens_match_only_when_every_byte_does() {
    assert!(same(b"abc", b"abc"));
    assert!(!same(b"abc", b"abd"));
    assert!(!same(b"abc", b"ab"));
    assert!(!same(b"", b"a"));
}

#[test]
fn a_caller_with_the_token_is_answered_and_one_without_is_refused() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let open = Arc::new(AtomicBool::new(true));
    let (asks, mut asked) = unbounded::<Ask>();
    let serving = open.clone();
    let door = thread::spawn(move || serve(listener, "secret", &serving, &asks));
    // The app's side: echo the words back.
    let app = thread::spawn(move || {
        futures::executor::block_on(async {
            while let Some(ask) = asked.next().await {
                ask.answer
                    .send(Reply::Ok(ask.words.join(" ")))
                    .expect("the caller waits");
            }
        })
    });
    let call = |token: &str, words: &[&str]| -> Reply {
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the door");
        let request = Request {
            token: token.into(),
            words: words.iter().map(|word| word.to_string()).collect(),
        };
        write_line(&stream, &request).expect("asked");
        read_line(&stream, PATIENCE).expect("answered")
    };
    assert_eq!(call("secret", &["read", "7"]), Reply::Ok("read 7".into()));
    assert_eq!(
        call("guess", &["read", "7"]),
        Reply::Error("the token is not this door's".into())
    );
    // A line that is no request fails that caller alone.
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the door");
    (&stream).write_all(b"not json\n").expect("written");
    let mut left = String::new();
    (&stream).read_to_string(&mut left).expect("closed");
    assert_eq!(left, "", "no answer, and the door goes on");
    assert_eq!(call("secret", &["sessions"]), Reply::Ok("sessions".into()));
    // A caller already in asks after the door shut, and runs nothing.
    let late = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the door");
    thread::sleep(Duration::from_millis(200));
    open.store(false, Ordering::SeqCst);
    let request = Request {
        token: "secret".into(),
        words: vec!["send".into(), "7".into(), "rm".into()],
    };
    write_line(&late, &request).expect("asked");
    let heard: Reply = read_line(&late, PATIENCE).expect("answered");
    assert_eq!(heard, Reply::Error(SHUT.into()));
    TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the wake");
    door.join().expect("the door ends");
    app.join().expect("the app ends");
}

/// The door's folder takes no executable path, so a `data` folder beside one never moves it.
#[test]
fn the_door_s_file_lies_in_the_platform_config_folder() {
    let config = dirs::config_dir().expect("a config folder");
    assert_eq!(
        folder().expect("the door's folder"),
        config.join("ELYTerminal")
    );
}

#[test]
fn the_door_s_file_is_the_user_s_alone() {
    let dir = std::env::temp_dir().join(format!("ely-control-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("a folder");
    let file = dir.join(FILE);
    write_private(&file, "1 a\n").expect("written");
    write_private(&file, "2 b\n").expect("written again over the first");
    assert_eq!(fs::read_to_string(&file).expect("read"), "2 b\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&file).expect("its mode").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    fs::remove_dir_all(&dir).expect("removed");
}

/// A portable start saves its settings in `data`, so nothing else makes the door's folder.
#[test]
fn the_door_s_file_makes_its_folder() {
    let dir = std::env::temp_dir().join(format!("ely-control-folder-{}", std::process::id()));
    let file = dir.join("ELYTerminal").join(FILE);
    write_private(
        &file, "1 a
",
    )
    .expect("written with its folder");
    assert_eq!(
        fs::read_to_string(&file).expect("read"),
        "1 a
"
    );
    fs::remove_dir_all(&dir).expect("removed");
}

#[test]
fn a_line_that_drips_in_is_cut_at_its_deadline() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let drip = thread::spawn(move || {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the door");
        // Each byte comes well inside the deadline; the line never ends.
        while stream.write_all(b"x").is_ok() {
            thread::sleep(Duration::from_millis(50));
        }
    });
    let (stream, _) = listener.accept().expect("a caller");
    let began = Instant::now();
    let read = read_line::<Request>(&stream, Duration::from_millis(400));
    assert!(read.is_err(), "no line came");
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );
    drop(stream);
    drip.join().expect("the drip ends");
}

#[test]
fn a_door_leaves_another_copy_s_file() {
    let dir = std::env::temp_dir().join(format!("ely-control-leave-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("a folder");
    let file = dir.join(FILE);
    write_private(&file, "2 b\n").expect("written");
    leave(&file, "1 a\n");
    assert_eq!(fs::read_to_string(&file).expect("kept"), "2 b\n");
    leave(&file, "2 b\n");
    assert!(!file.exists(), "its own file goes");
    fs::remove_dir_all(&dir).expect("removed");
}

#[test]
fn a_line_holds_the_longest_and_no_byte_more() {
    // A JSON string of `bytes` bytes, then the newline, taken 4096 bytes at a time as a socket hands them over.
    let take = |bytes: usize| -> anyhow::Result<String> {
        let line = format!("\"{}\"\n", "x".repeat(bytes - 2));
        let mut held = Vec::new();
        for chunk in line.as_bytes().chunks(4096) {
            held.extend_from_slice(chunk);
            if let Some(value) = taken(&held)? {
                return Ok(value);
            }
        }
        panic!("the whole line came and none was taken");
    };
    assert_eq!(take(LONGEST - 1).expect("it fits").len(), LONGEST - 3);
    let over = take(LONGEST).expect_err("a byte too long");
    assert!(format!("{over:#}").contains("over"), "{over:#}");
}

#[test]
fn a_socket_s_longest_line_is_gathered_whole_across_its_reads() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let writer = thread::spawn(move || {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the door");
        let line = format!("\"{}\"\n", "x".repeat(LONGEST - 3));
        stream.write_all(line.as_bytes()).expect("the line leaves");
    });
    let (stream, _) = listener.accept().expect("a caller");
    // 120 s only calls a stuck read hung, 12 times the slowest healthy read seen under load; no part of what this asserts.
    let read = read_line::<String>(&stream, Duration::from_secs(120));
    assert_eq!(read.expect("the whole line").len(), LONGEST - 3);
    writer.join().expect("the writer ends");
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn new_s_relative_folder_is_made_absolute_against_the_caller_s() {
    let here = std::env::current_dir().expect("the test's folder");
    let sub = here
        .join("sub")
        .into_os_string()
        .into_string()
        .expect("text");
    let made = from_here(words(&["new", "sub"]), std::path::absolute).expect("made absolute");
    assert_eq!(made, words(&["new", &sub]));
    assert_eq!(
        from_here(words(&["new", &sub]), std::path::absolute).expect("kept"),
        words(&["new", &sub])
    );
    assert_eq!(
        from_here(words(&["new"]), std::path::absolute).expect("no folder"),
        words(&["new"])
    );
}

/// A caller whose folder is gone still lists, reads, sends and presses.
#[test]
fn only_new_s_folder_asks_for_the_caller_s() {
    let gone = |_: PathBuf| -> std::io::Result<PathBuf> { panic!("no folder to make absolute") };
    for asked in [
        &["sessions"][..],
        &["new"],
        &["read", "7"],
        &["send", "7", "sub"],
        &["key", "7", "enter"],
    ] {
        assert_eq!(from_here(words(asked), gone).expect("asked"), words(asked));
    }
    let gone = |_: PathBuf| Err(std::io::Error::other("the folder is gone"));
    let error = from_here(words(&["new", "sub"]), gone).expect_err("no folder to join");
    assert_eq!(
        format!("{error:#}"),
        "cannot make \"sub\" absolute: the folder is gone"
    );
}

#[test]
fn an_empty_folder_is_no_folder() {
    let error = from_here(words(&["new", ""]), std::path::absolute).expect_err("empty");
    assert!(
        format!("{error:#}").starts_with("cannot make \"\" absolute: "),
        "{error:#}"
    );
}

/// `C:sub` is relative to drive C's own current folder, which `join` would not reach.
#[cfg(windows)]
#[test]
fn a_drive_relative_folder_is_made_absolute() {
    let made = from_here(words(&["new", "C:sub"]), std::path::absolute).expect("made absolute");
    assert!(Path::new(&made[1]).is_absolute(), "{}", made[1]);
}

#[test]
fn new_in_a_missing_folder_answers_that_it_is_not_one() {
    let here = std::env::current_dir().expect("the test's folder");
    let missing = here
        .join("target")
        .join(format!("ely-control-missing-{}", std::process::id()));
    let missing = missing.to_str().expect("text");
    let error = existing(missing).expect_err("no such folder");
    assert_eq!(format!("{error:#}"), format!("{missing} is not a folder"));
    let file = std::env::current_exe().expect("the test binary");
    let file = file.to_str().expect("text");
    let error = existing(file).expect_err("a file");
    assert_eq!(format!("{error:#}"), format!("{file} is not a folder"));
    assert_eq!(
        existing(here.to_str().expect("text")).expect("a folder"),
        here
    );
}

/// A folder that cannot be read says why, not that it is no folder.
#[test]
fn an_unreadable_folder_names_its_cause() {
    use std::io::{Error, ErrorKind};
    let shut = Error::new(ErrorKind::PermissionDenied, "denied");
    let error = folder_in("/shut/in", Err(shut)).expect_err("unreadable");
    assert_eq!(format!("{error:#}"), "cannot read /shut/in: denied");
    let gone = Error::new(ErrorKind::NotFound, "gone");
    let error = folder_in("/gone", Err(gone)).expect_err("missing");
    assert_eq!(format!("{error:#}"), "/gone is not a folder");
    let error = folder_in("/a/file", Ok(false)).expect_err("a file");
    assert_eq!(format!("{error:#}"), "/a/file is not a folder");
    assert_eq!(
        folder_in("/a", Ok(true)).expect("a folder"),
        PathBuf::from("/a")
    );
}

/// Each way a door's wait for a `new` ends, entered by setting the flag and the answer in order.
#[test]
fn a_new_whose_caller_left_opens_nothing() {
    let ask = |verb: &str| {
        let (answer, answered) = mpsc::channel();
        let ask = Ask {
            words: words(&[verb]),
            answer,
            taken: Arc::default(),
        };
        (ask, answered)
    };
    let (soon, begun) = (Duration::from_millis(10), Duration::from_millis(200));
    // Not taken when the wait ends: the caller is told, and the app opens nothing.
    let (late, answered) = ask("new");
    assert_eq!(
        awaited(&answered, &late.taken, soon, begun),
        Reply::Error("the app did not answer in time".into())
    );
    assert!(!runs(&late), "a new nobody waits for opens nothing");
    // Another word still runs late, as it did.
    let (send, answered) = ask("send");
    assert_eq!(
        awaited(&answered, &send.taken, soon, begun),
        Reply::Error("the app did not answer in time".into())
    );
    assert!(runs(&send), "the other words run late as they did");
    // Taken and answered: the number reaches the caller.
    let (opened, answered) = ask("new");
    assert!(runs(&opened));
    opened
        .answer
        .send(Reply::Ok("7\n".into()))
        .expect("the caller waits");
    assert_eq!(
        awaited(&answered, &opened.taken, soon, begun),
        Reply::Ok("7\n".into())
    );
    // Taken and silent: one more bounded wait, then the truth.
    let (silent, answered) = ask("new");
    assert!(runs(&silent));
    let began = Instant::now();
    let told = awaited(&answered, &silent.taken, soon, begun);
    assert!(began.elapsed() >= soon + begun, "{:?}", began.elapsed());
    assert_eq!(
        told,
        Reply::Error("a session may have opened; the app did not answer in time".into())
    );
}

/// The door's timeouts reach the caller as its answer, written on the connection.
#[test]
fn a_caller_hears_that_the_app_did_not_answer() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let (asks, mut asked) = unbounded::<Ask>();
    let open = AtomicBool::new(true);
    let call = |verb: &str, send: &dyn Fn(Ask) -> Result<(), Ask>| -> Reply {
        let caller = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the door");
        let request = Request {
            token: "secret".into(),
            words: words(&[verb]),
        };
        write_line(&caller, &request).expect("asked");
        let (door, _) = listener.accept().expect("a caller");
        let soon = Duration::from_millis(10);
        serve_one(&door, "secret", &open, send, (soon, soon)).expect("served");
        read_line(&caller, PATIENCE).expect("an answer on the connection")
    };
    // The app never takes it: the plain timeout.
    let plain = |ask| asks.unbounded_send(ask).map_err(|error| error.into_inner());
    assert_eq!(
        call("new", &plain),
        Reply::Error("the app did not answer in time".into())
    );
    let untaken = asked.try_recv().expect("an ask");
    assert!(!runs(&untaken), "a new nobody waits for opens nothing");
    // The app begins the new as the door hands it over, before the door's wait starts, and stays silent.
    let (handed, held) = mpsc::channel();
    let app = move |ask: Ask| {
        assert!(runs(&ask), "the app takes it while its caller waits");
        handed.send(ask).map_err(|error| error.0)
    };
    assert_eq!(
        call("new", &app),
        Reply::Error("a session may have opened; the app did not answer in time".into())
    );
    let taken = held.try_recv().expect("the app took the ask");
    assert!(taken.taken.load(Ordering::SeqCst));
}
