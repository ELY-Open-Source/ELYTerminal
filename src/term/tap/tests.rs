use super::*;
use crate::term::mouse::MouseMode;

/// What the scanner finds in `chunks`, each one read: a body, or `RESET`.
fn scan(chunks: &[&[u8]]) -> Vec<String> {
    let mut scanner = Osc::default();
    let mut found = Vec::new();
    for chunk in chunks {
        scanner.feed(chunk, &mut |thing| {
            found.push(match thing {
                Found::Osc(body, _) => String::from_utf8(body.to_vec()).expect("utf-8"),
                Found::Long(body) => format!("LONG {}", body.len()),
                Found::Reset => "RESET".into(),
                Found::Push => "PUSH".into(),
                Found::Pop => "POP".into(),
            })
        });
    }
    found
}

/// What the scanner finds of a body past `most`.
fn long(most: usize) -> Vec<String> {
    vec![format!("LONG {most}")]
}

#[test]
fn finds_a_full_reset_between_bodies() {
    assert_eq!(
        scan(&[b"\x1b]0;a\x07\x1bc\x1b", b"c\x1b]0;b\x1b\\"]),
        ["0;a", "RESET", "RESET", "0;b"]
    );
    assert!(
        scan(&[b"\x1b[c\x1b]0;c"]).is_empty(),
        "DA1 and an unfinished body"
    );
    // vte passes DEL and high bytes by in an escape, and the reset still comes.
    assert_eq!(scan(&[b"\x1b\x7fc\x1b\xff", b"c"]), ["RESET", "RESET"]);
}

#[test]
fn a_sequence_counts_from_osc_through_st_skipped_controls_too() {
    let mut lengths = Vec::new();
    let mut osc = b"\x1b]7501;".to_vec();
    osc.extend([0; 5000]);
    osc.extend_from_slice(b"state=done\x07\x1b]0;t\x1b\\");
    Osc::default().feed(&osc, &mut |found| {
        if let Found::Osc(body, length) = found {
            lengths.push((body.len(), length));
        }
    });
    assert_eq!(lengths, [(15, 5018), (3, 7)]);
}

#[test]
fn finds_each_osc_body_across_reads_ended_as_vte_ends_it() {
    assert_eq!(scan(&[b"ab\x1b]7;file:///a\x07cd"]), ["7;file:///a"]);
    assert_eq!(
        scan(&[b"\x1b]7;file:", b"///b\x1b", b"\\"]),
        ["7;file:///b"]
    );
    assert_eq!(
        scan(&[b"\x1b", b"]133;A\x07\x1b]0;t\x1b\\"]),
        ["133;A", "0;t"]
    );
    assert_eq!(scan(&[b"\x1b]7;x\x18\x1b]7;y\x1a"]), ["7;x", "7;y"]);
    assert_eq!(scan(&[b"\x1b]7;cut\x1b]133;D;1\x07"]), ["7;cut", "133;D;1"]);
    assert_eq!(scan(&[b"\x1b]0;t\x1b[31m"]), ["0;t"]);
}

#[test]
fn controls_vte_skips_stay_out_of_a_body() {
    assert_eq!(scan(&[b"\x1b\x00]1\x0033;\x1fA\x07"]), ["133;A"]);
    assert_eq!(scan(&[b"\x1b[31m\x1bc"]), ["RESET"]);
}

#[test]
fn an_overlong_body_is_dropped() {
    let mut body = b"\x1b]7;".to_vec();
    body.extend(std::iter::repeat_n(b'a', MOST + 1));
    body.push(0x07);
    assert_eq!(scan(&[&body]), long(MOST));
    assert_eq!(scan(&[&body, b"\x1b]7;b\x07"]), [&long(MOST)[0], "7;b"]);
    // OSC 5522 keeps a 4096-byte chunk's base64 and keys.
    let most = clipboard::BODY;
    let chunk = |n| [&b"\x1b]5522;type=wdata;"[..], &vec![b'A'; n - 16], b"\x07"].concat();
    assert_eq!(scan(&[&chunk(most)]).concat().len(), most);
    assert_eq!(scan(&[&chunk(most + 1)]), long(most));
    let kept = scan(&[b"\x1b]5522;wdata;QQ\n==\x07"]);
    assert_eq!(kept, ["5522;wdata;QQ\n=="]);
}

#[test]
fn an_osc_99_body_holds_its_metadata_and_a_full_payload() {
    let osc = |length: usize| [&b"\x1b]99;"[..], &vec![b'a'; length - 3], b"\x07"].concat();
    assert_eq!(scan(&[&osc(notify::BODY)]).concat().len(), notify::BODY);
    assert_eq!(scan(&[&osc(notify::BODY + 1)]), long(notify::BODY));
}

#[test]
fn mouse_modes_follow_private_modes_in_order_across_reads() {
    use crate::term::mouse::{Format, Tracking};
    let mut modes = Modes::default();
    assert_eq!(modes.feed(b"a\x1b[?"), None);
    assert!(modes.feed(b"1006;9h").is_some());
    assert_eq!(modes.mode.format, Format::Sgr);
    assert_eq!(modes.mode.tracking, Tracking::X10);
    assert_eq!(modes.feed(b"\x1b[9m\x1b[?25l\x1b[?9"), None);
    assert!(modes.feed(b"l").is_some());
    assert_eq!(modes.mode.tracking, Tracking::Off);
    modes.feed(b"\x1b[?1000h\x1b[?9h\x1b[?9l");
    assert_eq!(modes.mode.tracking, Tracking::Off, "9 replaced 1000");
    modes.feed(b"\x1b[?1002h");
    let reset = modes.feed(b"\x1bc");
    assert_eq!(reset, Some(MouseMode::default()), "a reset ends it");
    modes.feed(b"\x1b[?09;\x1b[?1003h");
    assert_eq!(modes.mode.tracking, Tracking::Any);
}

#[test]
fn mouse_modes_read_through_controls_as_the_parser_does() {
    use crate::term::mouse::{Format, Tracking};
    let mut modes = Modes::default();
    modes.feed(b"\x1b[?1000\x00h\x1b[?1006");
    modes.feed(b"\x00h");
    let on = MouseMode {
        tracking: Tracking::Normal,
        format: Format::Sgr,
    };
    assert_eq!(
        modes.mode, on,
        "NUL runs inside a sequence, across reads too"
    );
    modes.feed(b"\x1b[?1000\x00l\x1b[?1006\x7f\xc3\xa9l");
    assert_eq!(
        modes.mode,
        MouseMode::default(),
        "DEL and high bytes are skipped"
    );
    modes.feed(b"\x1b\x07[?1002;12:9");
    modes.feed(b"9:1;9h");
    assert_eq!(
        modes.mode.tracking,
        Tracking::X10,
        "subparameters are skipped"
    );
    modes.feed(b"\x1b[?1003\x18h\x1b[?1003\x1ah");
    assert_eq!(modes.mode.tracking, Tracking::X10, "CAN and SUB cancel");
    let normal = |subparameters: usize| {
        [b"\x1b[?1000".as_slice(), &b":0".repeat(subparameters), b"h"].concat()
    };
    modes.feed(&normal(32));
    assert_eq!(
        modes.mode.tracking,
        Tracking::X10,
        "33 values: vte drops it"
    );
    modes.feed(&normal(31));
    assert_eq!(modes.mode.tracking, Tracking::Normal, "32 values hold");
}

/// The folder `body` names as Unix reads it.
fn unix(body: &[u8]) -> Option<PathBuf> {
    folder::folder_on(body, false)
}

#[test]
fn a_local_uri_gives_its_decoded_unix() {
    assert_eq!(
        unix(b"file:///tmp/ely%20dir"),
        Some(PathBuf::from("/tmp/ely dir"))
    );
    assert_eq!(unix(b"file://localhost/x"), Some(PathBuf::from("/x")));
    let host = gethostname::gethostname().into_string().expect("host");
    let named = format!("file://{host}/y");
    assert_eq!(unix(named.as_bytes()), Some(PathBuf::from("/y")));
    assert_eq!(
        unix("file:///%E4%B8%AD".as_bytes()),
        Some(PathBuf::from("/中"))
    );
}

#[test]
fn other_hosts_and_bad_uris_give_none() {
    assert_eq!(unix(b"file://elsewhere.invalid/tmp"), None);
    assert_eq!(unix(b"http://x/y"), None);
    assert_eq!(unix(b"file:///%FF"), None);
}

#[test]
fn windows_reads_a_drive_or_a_share_wsl_s_among_them() {
    let windows = |body: &str| folder::folder_on(body.as_bytes(), true);
    let wsl = r"\\wsl.localhost\Ubuntu\home\a b";
    let share = windows("file:////wsl.localhost/Ubuntu/home/a%20b");
    assert_eq!(share, Some(PathBuf::from(wsl)));
    let old = r"\\wsl$\Debian\x";
    assert_eq!(
        windows("file:////wsl%24/Debian/x"),
        Some(PathBuf::from(old))
    );
    let drive = windows("file:///C%3A/Users/me");
    assert_eq!(drive, Some(PathBuf::from("C:/Users/me")));
    assert_eq!(
        windows("file://wsl.localhost/Ubuntu/x"),
        None,
        "another host"
    );
    assert_eq!(
        windows("file:///home/me"),
        None,
        "a Linux path names no Windows folder"
    );
}

/// vte's own reading of `bytes`, under the same mode rules.
fn parsed(bytes: &[u8]) -> MouseMode {
    use alacritty_terminal::vte::{Params, Parser, Perform};
    struct Modes(MouseMode);
    impl Perform for Modes {
        fn csi_dispatch(&mut self, params: &Params, between: &[u8], ignore: bool, action: char) {
            if !ignore && between == b"?" && matches!(action, 'h' | 'l') {
                for param in params.iter() {
                    self.0.apply(u32::from(param[0]), action == 'h');
                }
            }
        }

        fn esc_dispatch(&mut self, between: &[u8], _: bool, byte: u8) {
            if between.is_empty() && byte == b'c' {
                self.0 = MouseMode::default();
            }
        }
    }
    let mut modes = Modes(MouseMode::default());
    Parser::new().advance(&mut modes, bytes);
    modes.0
}

#[test]
fn the_tap_reads_mouse_modes_as_vte_does_byte_by_byte() {
    let cases: [&[u8]; 10] = [
        b"\x1b[?1000;1006h\x1b[?1000\x00l",
        b"\x1b[?1000\x00h\x1b[?1006h\x1b[?1005\x0bh",
        b"\x1b\x00\x7f[?\x07100\xc3\xa90h\x1b[?1006\x08l",
        b"\x1b[?1002;12:99:1;9h\x1b[?:9h",
        b"\x1b[?1003\x18h\x1b[?1003\x1ah\x1b[?1003\x1b[?1002h",
        b"\x1b[?9h\x1b[?1000$h\x1b[?1000<h\x1b[>1000h\x1b[1000h",
        b"\x1b]0;x\x1b[?1000h\x07\x1bP?9h\x1b\\\x1b(c\x1bc",
        b"\x1b[?1000h\x1b[?1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;30;31;1003h",
        b"\x1b[?1000h\x1b[?1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;30;31;32;1003l",
        b"\x1b[?65537;1000h\x1b[?01002h\x1b[?h\x1b[?;1003h",
    ];
    let values = |subparameters: usize| {
        [
            b"\x1b[?1000h\x1b[?1003".as_slice(),
            &b":0".repeat(subparameters),
            b"h",
        ]
        .concat()
    };
    for case in cases
        .map(<[u8]>::to_vec)
        .into_iter()
        .chain([values(31), values(32)])
    {
        let case = case.as_slice();
        let mut modes = Modes::default();
        for end in 1..=case.len() {
            modes.feed(&case[end - 1..end]);
            assert_eq!(modes.mode, parsed(&case[..end]), "{case:?} to byte {end}");
        }
    }
}

#[test]
fn finds_the_title_stack_s_push_and_pop_as_vte_reads_them() {
    assert_eq!(scan(&[b"\x1b[22;0t\x1b[23;2t"]), ["PUSH", "POP"]);
    assert_eq!(
        scan(&[b"\x1b[2", b"2:1\x07t\x1b[23t"]),
        ["PUSH", "POP"],
        "across reads, a control run"
    );
    for other in [
        &b"\x1b[?22t"[..],
        b"\x1b[22$t",
        b"\x1b[1;22t",
        b"\x1b[t",
        b"\x1b[22\x18t",
        b"\x1b[24t",
    ] {
        assert!(
            scan(&[other]).is_empty(),
            "{}",
            String::from_utf8_lossy(other)
        );
    }
    let mut many = b"\x1b[22".to_vec();
    many.extend(std::iter::repeat_n(&b";1"[..], 32).flatten());
    many.push(b't');
    assert!(scan(&[&many]).is_empty(), "vte drops one past 32 fields");
    assert_eq!(
        scan(&[b"\x1b[22t\x1b]2;t\x07\x1b[23t"]),
        ["PUSH", "2;t", "POP"]
    );
}

#[test]
fn a_title_s_body_holds_65536_bytes_and_another_s_4096() {
    let osc = |number: &str, length: usize| {
        [
            format!("\x1b]{number};").as_bytes(),
            &vec![b'a'; length],
            b"\x07",
        ]
        .concat()
    };
    let longest = scan(&[&osc("2", titles::LONGEST - 2)]);
    assert_eq!(longest.concat().len(), titles::LONGEST);
    assert_eq!(
        scan(&[&osc("0", titles::LONGEST - 1)]),
        long(titles::LONGEST)
    );
    assert_eq!(
        scan(&[&osc("7", MOST - 1)]),
        long(MOST),
        "another stays at 4096"
    );
}

#[cfg(windows)]
#[test]
fn win32_input_mode_follows_conptys_ask_until_a_full_reset() {
    let mut modes = Modes::default();
    modes.feed(b"\x1b[c\x1b[?1004h\x1b[?9001h");
    assert!(modes.win32);
    modes.feed(b"\x1b[?9001l");
    assert!(!modes.win32);
    modes.feed(b"\x1b[?9001h\x1bc");
    assert!(!modes.win32, "a full reset ends it");
}

/// A pty reading `chunks`, then nothing, as alacritty's Windows reader.
struct Chunks {
    chunks: std::collections::VecDeque<Vec<u8>>,
    /// Reads that found nothing.
    dry: usize,
    sink: io::Sink,
}

impl Chunks {
    fn tapped(chunks: impl IntoIterator<Item = Vec<u8>>) -> Tapped<Self> {
        let (sender, _) = futures::channel::mpsc::unbounded();
        let chunks = chunks.into_iter().collect();
        let pty = Self {
            chunks,
            dry: 0,
            sink: io::sink(),
        };
        Tapped::new(pty, sender, 1, Arc::new(Wake::new().expect("a wake")))
    }
}

impl io::Read for Chunks {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(mut chunk) = self.chunks.pop_front() else {
            self.dry += 1;
            return Ok(0);
        };
        let count = chunk.len().min(buf.len());
        buf[..count].copy_from_slice(&chunk[..count]);
        if count < chunk.len() {
            self.chunks.push_front(chunk.split_off(count));
        }
        Ok(count)
    }
}

impl EventedReadWrite for Chunks {
    type Reader = Self;
    type Writer = io::Sink;

    unsafe fn register(&mut self, _: &Arc<Poller>, _: Event, _: PollMode) -> io::Result<()> {
        Ok(())
    }

    fn reregister(&mut self, _: &Arc<Poller>, _: Event, _: PollMode) -> io::Result<()> {
        Ok(())
    }

    fn deregister(&mut self, _: &Arc<Poller>) -> io::Result<()> {
        Ok(())
    }

    fn reader(&mut self) -> &mut Self {
        self
    }

    fn writer(&mut self) -> &mut io::Sink {
        &mut self.sink
    }
}

impl EventedPty for Chunks {
    fn next_child_event(&mut self) -> Option<ChildEvent> {
        None
    }
}

impl OnResize for Chunks {
    fn on_resize(&mut self, _: WindowSize) {}
}

#[test]
fn a_resize_waits_for_all_the_output_written_before_it() {
    use alacritty_terminal::{
        event_loop::{EventLoop, Msg},
        grid::Dimensions,
        index::{Column, Line},
        term::Config,
    };
    // More output than the loop parses in one locked turn, then a prompt its shell draws again.
    let output = "line\r\n".repeat(40_000);
    let prompt = "\x1b]133;A;redraw=1\x07PROMPT--------------\r\n> ";
    let stream = [output.as_bytes(), prompt.as_bytes()].concat();
    let (sender, _events) = futures::channel::mpsc::unbounded();
    let listener = Listener {
        sender: sender.clone(),
        pid: 1,
    };
    let size = TermSize::new(20, 8);
    let term = Term::new(Config::default(), &size, listener.clone());
    let term = Arc::new(FairMutex::new(term));
    let mut tapped = Chunks::tapped(stream.chunks(4096).map(<[u8]>::to_vec));
    tapped.events = sender;
    let graphics = crate::term::graphics::Graphics::new(1, (20, 8), (8, 16)).shared();
    let tapped = tapped.sizing(term.clone(), graphics.clone());
    let event_loop = EventLoop::new(term.clone(), listener, tapped, false, false).expect("a loop");
    // Both wait in the channel, so the loop takes up the resize first and then ends.
    let channel = event_loop.channel();
    let resize = crate::term::pty::fit(12, 8, (10, 20));
    channel.send(Msg::Resize(resize)).expect("the resize sent");
    channel.send(Msg::Shutdown).expect("the shutdown sent");
    event_loop.spawn().join().expect("the loop ended");
    let term = term.lock();
    let shown: Vec<String> = (0..term.screen_lines() as i32)
        .map(|line| {
            let row = &term.grid()[Line(line)];
            let text: String = (0..term.columns()).map(|at| row[Column(at)].c).collect();
            text.trim_end().to_string()
        })
        .collect();
    assert_eq!(
        shown[5..],
        ["line", "PROMPT------", ">"],
        "the prompt written before the resize is parsed at the old width: {shown:#?}"
    );
    let cell = graphics.lock().expect("graphics").cell;
    assert_eq!(cell, (10, 20), "the cell's pixels come with the counts");
}

#[test]
fn a_read_passes_nothing_only_once_its_pty_ran_dry() {
    let mut buf = vec![0; 1 << 20];
    // An escape cut after its ESC.
    let mut tapped = Chunks::tapped([b"\x1b".to_vec(), b"[31mred".to_vec()]);
    let got = io::Read::read(&mut tapped, &mut buf).expect("a read");
    assert_eq!(&buf[..got], b"\x1b[31mred");
    assert_eq!(tapped.inner.dry, 1);
    // A mark held whole past a read's room.
    let mark = [b"\x1b]133;A;".as_slice(), &[b'k'; 3000], b"\x07ok"].concat();
    let mut tapped = Chunks::tapped(mark.chunks(700).map(<[u8]>::to_vec));
    let got = io::Read::read(&mut tapped, &mut buf).expect("a read");
    assert!(buf[..got].ends_with(b"ok"), "the mark and what follows it");
    assert_eq!(tapped.inner.dry, 1);
}

#[test]
fn an_escape_held_at_a_full_read_goes_on_with_the_next_full_one() {
    let mut buf = vec![0; 1 << 20];
    let take = (buf.len() - prompts::SLACK) / prompts::GROWTH;
    let stream = [
        vec![b'x'; take - 1],
        b"\x1b[0m".to_vec(),
        vec![b'y'; 2 * take],
    ]
    .concat();
    let mut tapped = Chunks::tapped([stream]);
    let first = io::Read::read(&mut tapped, &mut buf).expect("a read");
    assert_eq!(first, take - 1, "the ESC waits");
    let second = io::Read::read(&mut tapped, &mut buf).expect("a read");
    let full = (buf.len() - 1 - prompts::SLACK) / prompts::GROWTH;
    assert_eq!(second, 1 + full, "the ESC and a full read");
    assert_eq!(&buf[..4], b"\x1b[0m");
}

#[cfg(windows)]
#[test]
fn a_turn_s_bytes_with_more_waiting_wake_the_event_loop_once() {
    let mut tapped = Chunks::tapped((0..64).map(|_| vec![b'a'; 4096]));
    let poller = Arc::new(Poller::new().expect("a poller"));
    unsafe { tapped.register(&poller, Event::readable(0), PollMode::Level) }.expect("registered");
    let mut buf = vec![0; 1 << 20];
    let mut events = polling::Events::new();
    let mut passed = 0;
    while passed < TURN {
        events.clear();
        poller
            .wait(&mut events, Some(std::time::Duration::ZERO))
            .expect("a wait");
        assert!(events.is_empty(), "woken after {passed} bytes");
        passed += io::Read::read(&mut tapped, &mut buf).expect("a read");
    }
    events.clear();
    poller
        .wait(&mut events, Some(std::time::Duration::ZERO))
        .expect("a wait");
    let woken: Vec<Event> = events.iter().collect();
    assert_eq!(woken.len(), 1);
    assert!(woken[0].readable);
    assert_eq!(woken[0].key, alacritty_terminal::tty::PTY_READ_WRITE_TOKEN);
}

#[test]
fn only_the_session_s_own_named_prompt_names_its_shell() {
    let (events, mut heard) = futures::channel::mpsc::unbounded();
    let (mut kitty, mut titles, mut shell, mut last) =
        (Kitty::default(), Titles::default(), Shell::default(), None);
    let mut rewriter = Prompts::default();
    let mut prompt = |body: &[u8], group: i32, shell: &mut Shell| {
        report(
            Found::Osc(body, body.len()),
            &events,
            10,
            &mut last,
            (&mut kitty, &mut titles, shell, &mut rewriter),
            (&|| Some(group), &|_, _| false, &|_| false),
        );
        match heard.try_recv() {
            Ok(PtyEvent::Mark(_, holder)) => holder,
            other => panic!("no mark: {other:?}"),
        }
    };
    // A nested zsh names its prompts in its own group.
    assert_eq!(
        prompt(b"133;A;aid=elyterminal", 20, &mut shell),
        Holder::Shell
    );
    assert!(!shell.named);
    // Back in fish, its unnamed prompt is the shell's.
    assert_eq!(prompt(b"133;A", 10, &mut shell), Holder::Shell);
    assert_eq!(
        prompt(b"133;A;aid=elyterminal", 10, &mut shell),
        Holder::Shell
    );
    assert!(shell.named);
    assert_eq!(prompt(b"133;A", 10, &mut shell), Holder::Unknown);
}
