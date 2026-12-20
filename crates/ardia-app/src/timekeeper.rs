use std::sync::Arc;
use std::time::Duration;

use ardia_state::model::Millis;
use ardia_state::{BrowserStore, Interest, Subscription, Topics};
use parking_lot::{Condvar, Mutex};

use crate::coordinator::AppCoordinator;

pub const LONGEST_WAIT: Duration = Duration::from_secs(60);
const SHORTEST_WAIT: Duration = Duration::from_secs(1);

pub type Job = Box<dyn FnMut() -> Option<Duration> + Send>;

pub fn wait_after(next: Option<Millis>, now: Millis) -> Duration {
    match next {
        None => LONGEST_WAIT,
        Some(at) => Duration::from_millis(at.saturating_sub(now).max(0) as u64)
            .clamp(SHORTEST_WAIT, LONGEST_WAIT),
    }
}

#[derive(Default)]
struct Rung {
    again: bool,
    stopped: bool,
}

#[derive(Default)]
pub struct Bell {
    rung: Mutex<Rung>,
    wake: Condvar,
}

impl Bell {
    pub fn ring(&self) {
        self.rung.lock().again = true;
        self.wake.notify_all();
    }

    fn stop(&self) {
        self.rung.lock().stopped = true;
        self.wake.notify_all();
    }

    fn rest(&self, wait: Option<Duration>) -> bool {
        let mut rung = self.rung.lock();
        if !rung.again && !rung.stopped {
            match wait {
                Some(wait) => {
                    self.wake
                        .wait_while_for(&mut rung, |rung| !rung.again && !rung.stopped, wait);
                }
                None => self
                    .wake
                    .wait_while(&mut rung, |rung| !rung.again && !rung.stopped),
            }
        }
        rung.again = false;
        !rung.stopped
    }
}

pub struct Timekeeper {
    bell: Arc<Bell>,
    _settings: Subscription,
}

impl Drop for Timekeeper {
    fn drop(&mut self) {
        self.bell.stop();
    }
}

pub fn start(coordinator: &AppCoordinator) -> Option<Timekeeper> {
    let bell = Arc::new(Bell::default());
    let jobs = vec![
        crate::snooze_waker::job(coordinator.store(), Box::new(ardia_state::store::now_ms)),
        crate::auto_reloader::job(coordinator),
        crate::page_watcher::job(coordinator, Arc::clone(&bell)),
    ];
    start_with(coordinator.store(), bell, jobs)
}

pub fn start_with(
    store: &Arc<BrowserStore>,
    bell: Arc<Bell>,
    mut jobs: Vec<Job>,
) -> Option<Timekeeper> {
    let ringer = Arc::clone(&bell);
    let settings = store.subscribe(Interest::Topics(Topics::SETTINGS), move |_| ringer.ring());
    let sleeper = Arc::clone(&bell);
    let spawned =
        crate::counted::thread_under("ardia-timekeeper", crate::counted::token(), move || {
            while sleeper.rest(jobs.iter_mut().filter_map(|job| job()).min()) {}
        });
    if let Err(problem) = spawned {
        log::warn!("snoozed, watched and reloading tabs can't keep time: {problem}");
        return None;
    }
    Some(Timekeeper {
        bell,
        _settings: settings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_runs_to_the_next_time_within_a_minute() {
        assert_eq!(wait_after(None, 0), LONGEST_WAIT);
        assert_eq!(wait_after(Some(60 * 60 * 1000), 0), LONGEST_WAIT);
        assert_eq!(wait_after(Some(5_000), 0), Duration::from_millis(5_000));
        assert_eq!(wait_after(Some(0), 10), SHORTEST_WAIT);
    }

    #[test]
    fn a_ring_before_the_rest_is_never_lost() {
        let bell = Bell::default();
        bell.ring();
        assert!(bell.rest(None));
        bell.stop();
        assert!(!bell.rest(None));
    }
}
