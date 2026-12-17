use std::sync::{Arc, Weak};
use std::time::Duration;

use ardia_state::auto_reload::Plan;
use ardia_state::store::now_ms;
use ardia_ui::{HostCommand, UiHost};
use parking_lot::{Condvar, Mutex};

use crate::coordinator::AppCoordinator;
use crate::snooze_waker::wait_after;

struct Shared {
    coordinator: Weak<AppCoordinator>,
    plan: Mutex<Plan>,
    stopped: Mutex<bool>,
    wake: Condvar,
}

pub struct AutoReloader {
    shared: Arc<Shared>,
}

impl Drop for AutoReloader {
    fn drop(&mut self) {
        *self.shared.stopped.lock() = true;
        self.shared.wake.notify_all();
    }
}

impl Shared {
    fn check(&self) -> Option<Duration> {
        let coordinator = self.coordinator.upgrade()?;
        let now = now_ms();
        let turn = coordinator
            .store()
            .read(|state| self.plan.lock().turn(state, now));
        if !turn.reload.is_empty() {
            let tabs = turn.reload;
            coordinator.post(move |me| {
                for tab in tabs {
                    me.send(HostCommand::Reload(tab, false));
                }
            });
        }
        Some(wait_after(turn.next, now))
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

pub fn start(coordinator: &AppCoordinator) -> Option<AutoReloader> {
    let shared = Arc::new(Shared {
        coordinator: coordinator.weak(),
        plan: Mutex::new(Plan::default()),
        stopped: Mutex::new(false),
        wake: Condvar::new(),
    });
    let runner = Arc::clone(&shared);
    let spawned =
        crate::counted::thread_under("ardia-auto-reloader", crate::counted::token(), move || {
            runner.run()
        });
    if let Err(problem) = spawned {
        log::warn!("tabs set to reload on their own can't: {problem}");
        return None;
    }
    Some(AutoReloader { shared })
}
