//! The start's end, which the control door and sessions Windows hands over wait for, as they read the main window.

use std::future::Future;

use futures::{
    FutureExt as _, Stream, StreamExt as _,
    channel::oneshot::{self, Canceled},
    future::Shared,
};
use gpui::{App, AsyncApp, Global};

/// Sent once the start's main window is open and holds what it restored; dropped unsent, the start failed.
pub struct Ready(oneshot::Sender<()>);

impl Ready {
    pub fn send(self) {
        log::info!("app: the start is done");
        if self.0.send(()).is_err() {
            log::error!("app: the start's end reached nothing waiting for it");
        }
    }
}

struct Started(Shared<oneshot::Receiver<()>>);

impl Global for Started {}

/// The start's end, to be sent once the start is done.
pub(super) fn gate(cx: &mut App) -> Ready {
    let (ready, started) = oneshot::channel();
    cx.set_global(Started(started.shared()));
    Ready(ready)
}

/// Hands each of `items` to `take` in turn, once the start is done; none, should it fail.
pub fn after_start<T: 'static>(
    items: impl Stream<Item = T> + 'static,
    owner: &'static str,
    cx: &mut App,
    mut take: impl AsyncFnMut(T, &mut AsyncApp) + 'static,
) {
    let started = cx.global::<Started>().0.clone();
    cx.spawn(async move |cx| after(started, items, owner, async |item| take(item, cx).await).await)
        .detach();
}

async fn after<T>(
    started: impl Future<Output = Result<(), Canceled>>,
    items: impl Stream<Item = T>,
    owner: &str,
    mut take: impl AsyncFnMut(T),
) {
    if started.await.is_err() {
        return log::error!("{owner}: the start did not finish, so nothing is taken");
    }
    futures::pin_mut!(items);
    while let Some(item) = items.next().await {
        take(item).await;
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use futures::{channel::mpsc, executor::LocalPool, task::LocalSpawnExt as _};

    use super::*;

    #[test]
    fn an_item_handed_over_before_the_start_ends_is_taken_after_it() {
        let mut pool = LocalPool::new();
        let (ready, started) = oneshot::channel();
        let (send, items) = mpsc::unbounded();
        let taken = Rc::new(RefCell::new(Vec::new()));
        let into = taken.clone();
        pool.spawner()
            .spawn_local(after(started, items, "test", async move |item| {
                into.borrow_mut().push(item)
            }))
            .unwrap();
        send.unbounded_send(1).unwrap();
        pool.run_until_stalled();
        assert!(taken.borrow().is_empty(), "taken before the start ended");
        ready.send(()).unwrap();
        pool.run_until_stalled();
        send.unbounded_send(2).unwrap();
        pool.run_until_stalled();
        assert_eq!(*taken.borrow(), [1, 2]);
    }

    #[test]
    fn a_start_that_fails_takes_nothing() {
        let mut pool = LocalPool::new();
        let (ready, started) = oneshot::channel::<()>();
        let (send, items) = mpsc::unbounded();
        let taken = Rc::new(RefCell::new(Vec::new()));
        let into = taken.clone();
        pool.spawner()
            .spawn_local(after(started, items, "test", async move |item| {
                into.borrow_mut().push(item)
            }))
            .unwrap();
        send.unbounded_send(1).unwrap();
        drop(ready);
        pool.run_until_stalled();
        assert!(taken.borrow().is_empty());
    }
}
