use super::*;

/// Throwaway keys, never the ones Windows reads: the root, its classes and its startup key.
fn scratch(name: &str) -> (String, String, String) {
    let root = format!(
        r"Software\ELYTerminalTest\{}-defterm-{name}",
        std::process::id()
    );
    (format!(r"{root}\Classes"), format!(r"{root}\Startup"), root)
}

#[test]
fn the_default_is_made_read_and_restored_under_its_keys() {
    let (classes, startup, root) = scratch("made");
    let keys = Keys {
        classes: &classes,
        startup: &startup,
    };
    crate::term::beside_test().expect("ConPTY beside the test");
    let exe = std::env::current_exe().expect("this test");
    assert_eq!(read(&keys, &exe).expect("a read"), Default::Elsewhere);
    make(&keys, &exe).expect("made");
    assert_eq!(read(&keys, &exe).expect("a read"), Default::Ours);
    let stub = registry::text(
        &format!(r"{classes}\Interface\{}\ProxyStubClsid32", INTERFACES[1]),
        None,
    );
    assert_eq!(stub.expect("a read"), Some(PROXY.into()));
    let moved = Path::new(r"D:\Tools\elyterminal.exe");
    assert_eq!(
        read(&keys, moved).expect("a read"),
        Default::Copy(command(&exe).to_string_lossy().into())
    );
    restore(&keys).expect("restored");
    assert_eq!(read(&keys, &exe).expect("a read"), Default::Elsewhere);
    let console = registry::text(&startup, Some("DelegationConsole")).expect("a read");
    assert_eq!(console, None);
    registry::delete_tree(&root).expect("the scratch key goes");
}

#[test]
fn restore_leaves_another_terminal_chosen() {
    let (classes, startup, root) = scratch("other");
    let keys = Keys {
        classes: &classes,
        startup: &startup,
    };
    let other = "{E12CFF52-A866-4C77-9A90-F570A7AA2C6B}";
    set(&startup, Some("DelegationTerminal"), other.as_ref()).expect("set");
    restore(&keys).expect("restored");
    let kept = registry::text(&startup, Some("DelegationTerminal")).expect("a read");
    assert_eq!(kept, Some(other.into()));
    registry::delete_tree(&root).expect("the scratch key goes");
}

#[test]
fn a_program_without_openconsole_beside_it_is_refused() {
    let (classes, startup, _) = scratch("refused");
    let keys = Keys {
        classes: &classes,
        startup: &startup,
    };
    let error = make(&keys, Path::new(r"C:\nowhere\elyterminal.exe")).expect_err("no ConPTY");
    assert!(error.to_string().contains("OpenConsole.exe"), "{error}");
}

/// What the listener does to the count: takes a handoff, or sees its adoption fail.
#[derive(Clone, Copy)]
enum Step {
    Take,
    Fail,
}

/// `until_none_held` raced on one thread: the steps `before` and `after` the deadline; true once it says stop.
fn stopped(before: &[Step], after: &[Step], windowless: bool) -> bool {
    use std::{cell::RefCell, rc::Rc};

    use futures::{channel::oneshot, executor::LocalPool, task::LocalSpawnExt as _};
    let mut pool = LocalPool::new();
    let (holding, held) = held();
    let (deadline, reached) = oneshot::channel::<()>();
    let answer = Rc::new(RefCell::new(None));
    let into = answer.clone();
    pool.spawner()
        .spawn_local(async move {
            let stops =
                until_none_held(async { reached.await.unwrap() }, held, || windowless).await;
            *into.borrow_mut() = Some(stops);
        })
        .unwrap();
    let run = |steps: &[Step], pool: &mut LocalPool| {
        for step in steps {
            holding.add(match step {
                Step::Take => 1,
                Step::Fail => -1,
            });
            pool.run_until_stalled();
        }
    };
    run(before, &mut pool);
    deadline.send(()).unwrap();
    pool.run_until_stalled();
    run(after, &mut pool);
    let answered = *answer.borrow();
    answered == Some(true)
}

#[test]
fn a_copy_com_started_stops_once_it_holds_no_session_and_no_window_from_its_deadline_on() {
    use Step::{Fail, Take};
    assert!(
        !stopped(&[Take], &[], true),
        "a session taken at 29 s, its window still opening at 30 s"
    );
    assert!(stopped(&[], &[], true), "no session by 30 s");
    assert!(
        stopped(&[Take, Fail], &[], true),
        "the one session taken failed"
    );
    assert!(
        stopped(&[Take], &[Fail], true),
        "pending at 30 s, failed after"
    );
    assert!(
        !stopped(&[Take], &[], true),
        "pending at 30 s, then adopted"
    );
    assert!(
        !stopped(&[Take, Take], &[Fail], true),
        "two pending at 30 s, one failed after"
    );
    assert!(
        !stopped(&[Take], &[Fail], false),
        "failed after its window opened"
    );
}
