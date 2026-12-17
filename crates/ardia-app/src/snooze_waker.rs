use std::sync::{Arc, Weak};
use std::time::Duration;

use ardia_state::BrowserStore;
use ardia_state::model::Millis;
use ardia_state::snooze;
use ardia_state::store::now_ms;
use parking_lot::{Condvar, Mutex};

pub const LONGEST_WAIT: Duration = Duration::from_secs(60);
const SHORTEST_WAIT: Duration = Duration::from_secs(1);

struct Shared {
    store: Weak<BrowserStore>,
    stopped: Mutex<bool>,
    wake: Condvar,
    clock: Box<dyn Fn() -> Millis + Send + Sync>,
}

pub struct SnoozeWaker {
    shared: Arc<Shared>,
}

impl Drop for SnoozeWaker {
    fn drop(&mut self) {
        *self.shared.stopped.lock() = true;
        self.shared.wake.notify_all();
    }
}

pub fn wait_after(next: Option<Millis>, now: Millis) -> Duration {
    match next {
        None => LONGEST_WAIT,
        Some(at) => Duration::from_millis(at.saturating_sub(now).max(0) as u64)
            .clamp(SHORTEST_WAIT, LONGEST_WAIT),
    }
}

impl Shared {
    fn check(&self) -> Option<Duration> {
        let store = self.store.upgrade()?;
        let now = (self.clock)();
        for action in store.read(|state| snooze::wake_due(state, now)) {
            if let Err(problem) = store.dispatch(action) {
                log::warn!("a snoozed tab couldn't come back: {problem}");
            }
        }
        Some(wait_after(store.read(snooze::next_wake), (self.clock)()))
    }

    fn run(self: Arc<Self>) {
        while let Some(wait) = self.check() {
            let mut stopped = self.stopped.lock();
            if *stopped {
                return;
            }
            self.wake.wait_for(&mut stopped, wait);
            if *stopped {
                return;
            }
        }
    }
}

pub fn start(store: &Arc<BrowserStore>) -> Option<SnoozeWaker> {
    start_with(store, Box::new(now_ms))
}

pub fn start_with(
    store: &Arc<BrowserStore>,
    clock: Box<dyn Fn() -> Millis + Send + Sync>,
) -> Option<SnoozeWaker> {
    let shared = Arc::new(Shared {
        store: Arc::downgrade(store),
        stopped: Mutex::new(false),
        wake: Condvar::new(),
        clock,
    });
    let runner = Arc::clone(&shared);
    let spawned =
        crate::counted::thread_under("ardia-snooze-waker", crate::counted::token(), move || {
            runner.run()
        });
    if let Err(problem) = spawned {
        log::warn!("snoozed tabs can't come back on their own: {problem}");
        return None;
    }
    Some(SnoozeWaker { shared })
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use ardia_state::ids::IdGen;
    use ardia_state::snooze::SnoozedTab;
    use ardia_state::windows::WindowKind;
    use ardia_state::{Action, BrowserState, NewTab};

    use super::*;

    const HOUR: Millis = 60 * 60 * 1000;

    #[test]
    fn the_wait_runs_to_the_next_wake_within_a_minute() {
        assert_eq!(wait_after(None, 0), LONGEST_WAIT);
        assert_eq!(wait_after(Some(HOUR), 0), LONGEST_WAIT);
        assert_eq!(wait_after(Some(5_000), 0), Duration::from_millis(5_000));
        assert_eq!(wait_after(Some(0), 10), SHORTEST_WAIT);
    }

    #[test]
    fn a_due_tab_comes_back_without_anyone_asking() {
        let store = Arc::new(BrowserStore::in_memory(
            BrowserState::default(),
            IdGen::with_launch("w"),
        ));
        store
            .dispatch(Action::OpenWindow {
                kind: WindowKind::Main,
                profile: None,
                url: None,
                frame: None,
            })
            .expect("a window");
        let window = store
            .read(|s| s.window_order.first().cloned())
            .expect("a window");
        store
            .dispatch(Action::NewTab {
                window,
                tab: NewTab {
                    url: Some("https://front.example/".to_owned()),
                    ..NewTab::default()
                },
            })
            .expect("a tab");
        store
            .dispatch(Action::UpdateSettings {
                patch: ardia_state::settings::SettingsPatch::new().set(
                    snooze::KEY,
                    vec![SnoozedTab {
                        url: "https://later.example/".to_owned(),
                        title: "Later".to_owned(),
                        wake_at: 2 * HOUR,
                        profile_id: None,
                    }],
                ),
                from_sync: false,
            })
            .expect("the snooze saves");
        let _waker = start_with(&store, Box::new(|| 2 * HOUR)).expect("the waker starts");
        let deadline = Instant::now() + Duration::from_secs(10);
        let back = || {
            store.read(|s| {
                s.settings.snoozed_tabs.is_empty()
                    && s.tabs.values().any(|t| t.url == "https://later.example/")
            })
        };
        while !back() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(back(), "the snoozed tab is open again");
    }
}
