use std::time::Instant;

use ely_gpui_component::{
    buttons::{ButtonVariant, IconButton},
    i18n::text,
    primitives::{FocusScope, IconName},
    shell::{ColumnShell, ResizeBorder, ShellColumn},
    theme::{ActiveTheme, ControlSize},
    typography::Caption,
};
use gpui::{
    Action, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Render, StyleRefinement, Styled, Subscription, Task, Window, actions, div,
    prelude::FluentBuilder,
};

use crate::{
    blur::Blur,
    files::{Files, Here},
    git::panel::{Acted, GitPanel},
    menus,
    sessions::{self, Layout, Program, Session, orb},
    settings::{PanelTab, SettingsStore},
    term::{Events, Launch, Pty},
};

mod commands;
mod control;
mod events;
mod folder;
mod groups;
mod leave;
mod panel;
mod panes;
mod rename;
mod reorder;
mod restore;
mod session;
mod strip;
pub(crate) mod switch;
mod toggles;
pub(crate) mod wallpaper;
mod widths;

pub use folder::said;
pub use leave::Leave;
pub use restore::Keeps;
use strip::Left;
use toggles::column_toggle;
use widths::{Dragged, Side};

actions!(
    elyterminal,
    [
        ToggleSessions,
        TogglePanel,
        NewSession,
        CloseSession,
        NextSession,
        PreviousSession,
        LastSession,
        SplitRight,
        SplitDown,
        NextPane,
        PreviousPane
    ]
);

/// Swaps the shown pane with its neighbor toward a side, as Windows Terminal's `swapPane`.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = elyterminal, no_json)]
pub struct MovePane(pub crate::sessions::Toward);

/// Shows the session at this place, from 0; past the last one, the key goes on to the program.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = elyterminal, no_json)]
pub struct SelectSession(pub usize);

/// The key context of the main window's content.
pub const CONTEXT: &str = "Workspace";

/// The window's title while the program names none.
pub const TITLE: &str = "ELYTerminal";

/// The main window's content: sessions, the terminal, and Git or Files, in Ely's columns.
pub struct Workspace {
    focus: FocusHandle,
    sessions: Vec<Session>,
    /// The session shown.
    active: usize,
    files: Entity<Files>,
    git: Entity<GitPanel>,
    /// What the window shows of the desktop, and the blur behind it.
    background: Blur,
    /// Column widths a drag shows before the settings hold them.
    dragged: Dragged,
    /// Draws the window at each step of the status marks while one shown moves.
    ticking: Option<Task<()>>,
    /// The shells this system holds, found as the window opened.
    found: Vec<crate::profiles::Found>,
    choosing_folder: bool,
    folder_actions: bool,
    palette: switch::Palettes,
    /// The foot's scroll, so keys run only snippets in view.
    foot_scroll: gpui::ScrollHandle,
    /// The foot's scroll as the last frame drew it.
    foot_drawn: std::rc::Rc<std::cell::Cell<Option<gpui::Point<gpui::Pixels>>>>,
    /// The strip's scroll, and a focus handle for each session's item there.
    strip_scroll: gpui::ScrollHandle,
    strip_focus: std::collections::HashMap<gpui::EntityId, FocusHandle>,
    /// What the strip last scrolled for, noted as it is laid out; reset while it is hidden, so it scrolls again as it appears.
    strip_seen: std::rc::Rc<std::cell::Cell<strip::Seen>>,
    /// A close that waits for the user's word, and the programs it would end.
    leaving: Option<(Leave, Vec<String>)>,
    /// The sessions' groups, in the order their rows show.
    groups: Vec<groups::Group>,
    kept: restore::Kept,
    _settings: Subscription,
    _acted: Subscription,
    _here: Subscription,
}

impl Workspace {
    /// The window's content with its first session, `pty` started from `launch` to run `program`.
    pub fn new(
        (pty, events, launch): (Pty, Events, Launch),
        program: Program,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let git = cx.new(|cx| GitPanel::new(launch.cwd.clone(), window, cx));
        // A change the Git panel made shows in Files' marks too.
        let acted = cx.subscribe(&git, |this, _, _: &Acted, cx| {
            let folder = this.sessions[this.active].pane().folder.clone();
            this.files.update(cx, |files, cx| {
                // Git marks this host's folder alone.
                if files.remote().is_none() {
                    files.show(&folder, None, cx)
                }
            });
        });
        let files = cx.new(|cx| {
            let mut files = Files::new(launch.cwd.clone());
            files.poll(cx);
            files
        });
        let here = cx.subscribe_in(&files, window, |this, _, Here(folder), window, cx| {
            if let Err(error) = this.here(folder.clone(), window, cx) {
                folder::failed(error, window, cx);
            }
        });
        let mut workspace = Self {
            focus: cx.focus_handle(),
            sessions: Vec::new(),
            active: 0,
            files,
            git,
            background: Blur::new(window, SettingsStore::get(cx)),
            dragged: Dragged::default(),
            ticking: None,
            found: crate::profiles::detected(),
            choosing_folder: false,
            folder_actions: false,
            palette: switch::Palettes::new(window, cx),
            foot_scroll: gpui::ScrollHandle::new(),
            foot_drawn: Default::default(),
            strip_scroll: gpui::ScrollHandle::new(),
            strip_focus: Default::default(),
            strip_seen: Default::default(),
            leaving: None,
            groups: Vec::new(),
            kept: restore::Kept::at_quit(cx),
            _settings: cx.observe_global_in::<SettingsStore>(window, |this, window, cx| {
                this.background.follow(window, SettingsStore::get(cx));
                let settings = SettingsStore::get(cx);
                if !settings.show_panel || settings.panel != PanelTab::Files {
                    this.folder_actions = false;
                }
                cx.notify();
            }),
            _acted: acted,
            _here: here,
        };
        workspace.add((pty, events, launch), program, window, cx);
        workspace.select(0, window, cx);
        workspace
    }

    fn add(
        &mut self,
        started: (Pty, Events, Launch),
        program: Program,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pane = self.pane(started, program, window, cx);
        let id = pane.id();
        log::info!("app: session {} opens", self.sessions.len() + 1);
        // A new session joins the shown one's group.
        let group = self.sessions.get(self.active).and_then(|shown| shown.group);
        self.sessions.push(Session {
            id,
            panes: vec![pane],
            layout: Layout::Pane(id),
            focused: 0,
            name: String::new(),
            editing: None,
            bell: false,
            waiting: false,
            look: None,
            group,
        });
    }

    /// Notes each session's mark `now`, and draws the window at each step while one shown moves.
    fn tick(&mut self, now: Instant, cx: &mut Context<Self>) {
        let mut moving = false;
        for session in &mut self.sessions {
            moving |= session.note(now, cx);
        }
        let settings = SettingsStore::get(cx);
        let moving = moving
            && strip::chosen(settings.show_sessions, settings.session_strip) != Left::Neither;
        if moving == self.ticking.is_some() {
            return;
        }
        log::debug!("app: status marks {}", if moving { "move" } else { "rest" });
        self.ticking = moving.then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(orb::wait(Instant::now()))
                        .await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            })
        });
    }

    /// Shows session `index` and gives its terminal the keys.
    pub fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index < self.sessions.len() {
            self.show(index, window, cx);
            self.hand_keys(window, cx);
        }
    }

    /// Shows session `index` and clears its marks; keys stay.
    fn show(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index != self.active
            && let Some(hidden) = self.sessions.get(self.active)
        {
            for pane in &hidden.panes {
                pane.terminal.update(cx, |view, cx| {
                    view.let_go(cx);
                    view.set_front(false, window);
                });
            }
        }
        let session = &mut self.sessions[index];
        session.bell = false;
        session.waiting = false;
        for pane in &session.panes {
            pane.terminal
                .update(cx, |view, _| view.set_front(true, window));
        }
        self.active = index;
        self.show_folder(cx);
        log::debug!("app: session {} shown", index + 1);
        self.retitle(window);
        cx.notify();
    }

    /// Closes session `index`; its program hangs up. The last one closes the window.
    pub fn close(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.sessions.len() {
            return;
        }
        let session = self.sessions.remove(index);
        log::info!("app: session {} closes", index + 1);
        // Its textures leave the window's atlas with it.
        for pane in &session.panes {
            pane.terminal
                .update(cx, |view, _| view.set_front(false, window));
        }
        if self.sessions.is_empty() {
            log::info!("app: no session left; the window closes");
            self.flush(cx);
            window.remove_window();
            return;
        }
        let shown = index == self.active;
        self.active = sessions::after_close(self.active, index, self.sessions.len());
        self.prune_groups(window, cx);
        if shown {
            // Its keys go on once the frame drops its focus.
            self.show(self.active, window, cx);
        } else {
            cx.notify();
        }
    }

    /// Its sessions, in their rows' order.
    pub fn sessions(&self) -> &[Session] {
        &self.sessions
    }

    /// The session shown, at its place in the sessions' rows.
    pub fn shown(&self) -> usize {
        self.active
    }

    /// What the shown session is called.
    fn title(&self) -> &str {
        self.sessions.get(self.active).map_or(TITLE, Session::named)
    }

    fn retitle(&self, window: &mut Window) {
        let title = self.title();
        if window.window_title() != title {
            log::debug!("app: the title is {title:?}");
            window.set_window_title(title);
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.watch_keys(false, window, cx);
        self.background.fit(window);
        let now = Instant::now();
        self.tick(now, cx);
        self.keep(cx);
        let settings = SettingsStore::get(cx).clone();
        let base = cx.theme().colors.bg;
        let workspace = cx.entity();
        // It leads the first column or ends the last.
        let left = column_toggle(
            &workspace,
            ("toggle-sessions", IconName::PanelLeft),
            (
                settings.show_sessions,
                ["et.tip.hide_sessions", "et.tip.show_sessions"],
            ),
            |settings| settings.show_sessions = !settings.show_sessions,
            cx,
        );
        let right = column_toggle(
            &workspace,
            ("toggle-panel", IconName::PanelRight),
            (
                settings.show_panel,
                ["et.tip.hide_panel", "et.tip.show_panel"],
            ),
            |settings| settings.show_panel = !settings.show_panel,
            cx,
        );
        let gear = toggles::gear(cx);
        let end = div()
            .flex()
            .items_center()
            .gap_2()
            .child(right)
            .children(gear);
        let this = cx.entity();
        let mut shell = ColumnShell::new("workspace")
            .glass()
            .headers(!window.is_fullscreen())
            .on_close(move |window, cx| {
                if !this.update(cx, |this, cx| this.asks(Leave::Window, cx)) {
                    this.update(cx, |this, cx| this.flush(cx));
                    window.remove_window();
                }
            });
        let weak = cx.entity().downgrade();
        let shown = (self.sessions.get(self.active)).map(|session| {
            let many = session.panes.len() > 1;
            div()
                .size_full()
                .when(many, |panes| panes.p(cx.theme().handle_hit()))
                .child(panes::draw(&session.layout, session, &weak, window, cx))
        });
        let place = strip::chosen(settings.show_sessions, settings.session_strip);
        if place != Left::Strip {
            self.strip_seen.set(strip::Seen::default());
        }
        let strip = (place == Left::Strip).then(|| self.strip(now, window, cx));
        let mut terminal = ShellColumn::new("terminal")
            .title(self.title().to_string())
            .title_menu(rename::header(&cx.entity(), cx))
            .child(
                div().flex().size_full().children(strip).child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .children(shown)
                        .child(wallpaper::ruler()),
                ),
            );
        if place == Left::Column {
            let list = self.session_list(now, cx);
            let new = IconButton::new("new-session", IconName::Plus)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .tooltip(text(cx, "et.session.new", &[]))
                .on_click(move |_, window, cx| {
                    workspace.update(cx, |this, cx| this.new_session(window, cx))
                });
            let column = self
                .side_column(Side::Sessions, cx)
                .leading(left)
                .action(new)
                .action(crate::profiles::button(&cx.entity(), &self.found, cx));
            shell = shell.column(column.child(self.with_pinned(list, cx)));
        } else {
            terminal = terminal.leading(left);
        }
        if settings.show_panel {
            let tab = settings.panel;
            let switch = self.panel_tabs(cx);
            let quiet = self
                .sessions
                .get(self.active)
                .is_some_and(|session| !session.pane().reports);
            let caption = || {
                Caption::new(text(cx, "et.panel.no_folder", &[]))
                    .px_3()
                    .pt_2()
            };
            // Hidden, not dropped, so each keeps its state.
            let body = |on: bool| {
                div()
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .when(!on, |body| body.hidden())
            };
            // Git's list draws every row, so terminal output must not redraw it.
            let fill = || StyleRefinement::default().size_full();
            shell = shell.column(terminal).column(
                self.side_column(Side::Panel, cx)
                    .action(end)
                    // Below the title bar, clear of Windows' caption buttons.
                    .child(div().flex().justify_center().px_2().pt_2().child(switch))
                    .child(div().flex_none().child(self.folder_actions(cx)))
                    .children(quiet.then(caption))
                    .child(body(tab == PanelTab::Git).child(self.git.clone().cached(fill())))
                    .child(body(tab == PanelTab::Files).child(self.files.clone())),
            );
        } else {
            shell = shell.column(terminal.action(end));
        }
        // The context sits above the focus root, so its keys work wherever focus is; the palette sits outside it.
        let root = div()
            .size_full()
            .key_context(CONTEXT)
            .map(menus::window_actions)
            .on_action(cx.listener(|this, _: &ToggleSessions, _, cx| {
                this.toggle(
                    |settings| settings.show_sessions = !settings.show_sessions,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &TogglePanel, _, cx| {
                this.toggle(|settings| settings.show_panel = !settings.show_panel, cx)
            }))
            .on_action(cx.listener(|this, _: &NewSession, window, cx| this.new_session(window, cx)))
            .on_action(cx.listener(|this, _: &CloseSession, window, cx| {
                let focused = this.sessions[this.active].focused;
                this.close_asked(this.active, Some(focused), window, cx)
            }))
            .on_action(cx.listener(|this, _: &NextSession, window, cx| this.step(true, window, cx)))
            .on_action(
                cx.listener(|this, _: &PreviousSession, window, cx| this.step(false, window, cx)),
            )
            .on_action(cx.listener(|this, _: &SplitRight, window, cx| {
                this.split(gpui::Axis::Horizontal, window, cx)
            }))
            .on_action(cx.listener(|this, _: &SplitDown, window, cx| {
                this.split(gpui::Axis::Vertical, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &NextPane, window, cx| this.step_pane(true, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &PreviousPane, window, cx| this.step_pane(false, window, cx)),
            )
            .on_action(
                cx.listener(|this, MovePane(toward): &MovePane, _, cx| this.move_pane(*toward, cx)),
            )
            .on_action(cx.listener(|this, _: &LastSession, window, cx| {
                this.select(this.sessions.len().saturating_sub(1), window, cx)
            }))
            .on_action(cx.listener(|this, select: &SelectSession, window, cx| {
                if select.0 < this.sessions.len() {
                    this.select(select.0, window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(
                ResizeBorder::new()
                    .when(self.background.see_through(), ResizeBorder::glass)
                    .child(
                        FocusScope::new(&self.focus).root().size_full().child(
                            div()
                                .relative()
                                .size_full()
                                .children(wallpaper::paint(&settings, base, window, cx))
                                .child(shell)
                                .children(self.leave_prompt(cx)),
                        ),
                    ),
            );
        self.with_commands(root, cx)
    }
}
