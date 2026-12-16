// A release build on Windows opens no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::Context as _;
use ely_gpui_component::Assets;
use elyterminal::{
    app,
    sessions::{
        Program,
        saved::{self, Saved},
    },
    settings::{SettingsStore, StartIn},
    term::shell::{ShellIntegration, Start, command, folder_or_home, launch, shell_or_default},
    workspace::{Keeps, said},
};
use futures::StreamExt as _;
use gpui::{App, Task};

/// A Linux app with no display server fails at start instead of running headless.
#[cfg(target_os = "linux")]
fn application() -> gpui::Application {
    gpui_platform::linux(gpui::WindowingModes::WAYLAND | gpui::WindowingModes::X11)
}

#[cfg(not(target_os = "linux"))]
fn application() -> gpui::Application {
    gpui_platform::application()
}

/// Starts the app, done once the task its main window opens in is; on macOS a folder `dropped` on the icon before it started names the first session's.
fn run(dropped: &mut Vec<String>, cx: &mut App) -> anyhow::Result<Task<anyhow::Result<()>>> {
    #[cfg(windows)]
    if app::args::embedded(std::env::args_os().skip(1)) {
        log::info!("app: COM started this copy for a console session");
        let ready = app::start(cx)?;
        let (holding, held) = elyterminal::defterm::held();
        elyterminal::defterm::listen(Some(holding), cx)?;
        wait_for_handoff(held, cx);
        // No window opens before the first handed session, which opens one.
        ready.send();
        return Ok(Task::ready(Ok(())));
    }
    let mut asked = app::args::parse(std::env::args_os().skip(1))?;
    if asked.folder.is_none() && !dropped.is_empty() {
        let url = dropped.remove(0);
        match app::dropped_folder(&url) {
            Ok(folder) => {
                log::info!("app: starts in {}, dropped on the icon", folder.display());
                asked.folder = Some(folder);
            }
            Err(error) => log::error!("{error:#}"),
        }
    }
    let ready = app::start(cx)?;
    #[cfg(windows)]
    if let Err(error) = elyterminal::defterm::listen(None, cx) {
        log::error!("{error:#}");
    }
    // A run given a folder, a program or a title neither opens the sessions left nor keeps its own.
    let keeps = asked.folder.is_none() && asked.command.is_none() && asked.title.is_none();
    let left = match keeps.then(|| left(cx)).transpose() {
        Ok(left) => left.flatten(),
        Err(error) => {
            log::error!("{error:#}; this run keeps no sessions");
            cx.set_global(Keeps(false));
            None
        }
    };
    cx.try_global::<Keeps>()
        .is_none()
        .then(|| cx.set_global(Keeps(keeps)));
    if let Some((saved, first)) = left {
        match launch(
            first.0.as_str(),
            &first.1,
            Start::In(first.2),
            &cx.global::<ShellIntegration>().0,
        ) {
            Ok(started) => {
                let program = Program {
                    shell: first.0,
                    args: first.1,
                    ..Program::default()
                };
                let opening = app::open(started, program, cx)?;
                return Ok(cx.spawn(async move |cx| {
                    let main = opening.await?;
                    cx.update(|cx| {
                        main.update(cx, |workspace, window, cx| {
                            workspace.restore(saved, window, cx)
                        })?;
                        app::in_cells(main, cx)?;
                        cx.activate(true);
                        ready.send();
                        Ok(())
                    })
                }));
            }
            Err(error) => log::error!("sessions: the first pane left does not start: {error:#}"),
        }
    }
    let settings = SettingsStore::get(cx);
    let mut notices = Vec::new();
    let (launch, program) = if let Some((shell, args)) = asked.command {
        let folder = match asked.folder {
            Some(folder) => folder,
            None => std::env::current_dir().context("app: no current folder for -e")?,
        };
        let launch = command(&shell, &args, folder)?;
        let program = Program {
            shell,
            args,
            written: true,
            hold: asked.hold,
        };
        (launch, program)
    } else {
        if asked.hold {
            log::info!("app: --noclose without -e holds nothing; the shell's exit closes as ever");
        }
        // No session shows yet, so Session's folder means home.
        let start = match (asked.folder, settings.start_in) {
            (Some(folder), _) => Start::In(folder),
            (None, StartIn::Folder) => {
                let (start, gone) = folder_or_home(&settings.start_folder);
                notices.extend(gone.map(|gone| ("et.start.folder_gone", gone)));
                start
            }
            (None, StartIn::Home | StartIn::Session) => Start::Home,
        };
        let (shell, gone) = shell_or_default(&settings.shell);
        notices.extend(gone.map(|gone| ("et.start.shell_gone", gone)));
        let launch =
            launch(shell, &[], start, &cx.global::<ShellIntegration>().0).context("shell")?;
        let program = Program {
            shell: shell.to_string(),
            ..Program::default()
        };
        (launch, program)
    };
    let opening = app::open(launch, program, cx)?;
    Ok(cx.spawn(async move |cx| {
        let main = opening.await?;
        cx.update(|cx| {
            app::in_cells(main, cx)?;
            main.update(cx, |_, window, cx| said(notices, window, cx))?;
            if let Some(title) = asked.title {
                main.update(cx, |workspace, window, cx| {
                    workspace.name_shown(title, window, cx)
                })?;
            }
            cx.activate(true);
            ready.send();
            Ok(())
        })
    }))
}

/// Shows why the start failed; a dialog that does not open ends the app.
fn refuse(error: anyhow::Error, cx: &mut App) {
    let shown = app::refused(&error, cx);
    cx.spawn(async move |_| {
        if let Err(shown) = shown.await {
            log::error!("app: the refusal shows no dialog: {shown:#}");
            std::process::exit(1);
        }
    })
    .detach();
}

/// The sessions the last run left, while the settings ask for them, and their first pane's program, arguments and folder.
#[allow(clippy::type_complexity)]
fn left(cx: &App) -> anyhow::Result<Option<(Saved, (String, Vec<String>, std::path::PathBuf))>> {
    // Read whatever the setting says, so a file that does not read is never written over.
    let Some(saved) = saved::load(&saved::path()?)? else {
        return Ok(None);
    };
    if !SettingsStore::get(cx).restore_sessions {
        return Ok(None);
    }
    let Some(saved) = saved.kept(|folder| folder.is_dir()) else {
        log::info!("sessions: none left opens");
        return Ok(None);
    };
    let (shell, args, folder) = saved.sessions[0].layout.panes()[0];
    let first = (shell.to_string(), args.to_vec(), folder.to_path_buf());
    Ok(Some((saved, first)))
}

/// A copy COM started stops once, from 30 seconds on, it holds no session and has no window.
#[cfg(windows)]
fn wait_for_handoff(held: elyterminal::defterm::Held, cx: &mut App) {
    let deadline = cx
        .background_executor()
        .timer(std::time::Duration::from_secs(30));
    let app = cx.to_async();
    cx.spawn(async move |_| {
        let windowless = || app.update(|cx| cx.windows().is_empty());
        if elyterminal::defterm::until_none_held(deadline, held, windowless).await {
            log::error!("app: COM started this copy, and no console session came in 30 seconds");
            std::process::exit(1);
        }
    })
    .detach();
}

fn main() {
    if let Some(code) = elyterminal::control::command_line() {
        std::process::exit(code);
    }
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("elyterminal=info,ely_gpui_component=info"),
    )
    .init();
    let application = application().with_assets(Assets);
    // AppKit hands a folder dropped on the icon over before the app starts, and while it runs.
    let (send, mut urls) = futures::channel::mpsc::unbounded::<String>();
    application.on_open_urls(move |dropped| {
        for url in dropped {
            if let Err(error) = send.unbounded_send(url) {
                log::error!("app: a folder dropped on the icon is lost: {error}");
            }
        }
    });
    application.run(move |cx: &mut App| {
        ely_gpui_component::init(cx).expect("Ely failed to start");
        let mut dropped = Vec::new();
        while let Ok(url) = urls.try_recv() {
            dropped.push(url);
        }
        let started = match run(&mut dropped, cx) {
            Ok(started) => started,
            Err(error) => return refuse(error, cx),
        };
        cx.spawn(async move |cx| {
            if let Err(error) = started.await {
                return cx.update(|cx| refuse(error, cx));
            }
            let later = futures::stream::iter(dropped).chain(urls);
            futures::pin_mut!(later);
            while let Some(url) = later.next().await {
                if let Err(error) = cx.update(|cx| app::dropped(&url, cx)) {
                    log::error!("{error:#}");
                }
            }
        })
        .detach();
    });
}
