use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use ardia_state::page_watch::{self, Change, Plan, Price, Snapshot};
use ardia_state::store::now_ms;
use ardia_state::{Action, DataDir, TabId};
use ardia_ui::{HostCommand, UiHost};
use parking_lot::{Condvar, Mutex};
use serde::Deserialize;
use serde_json::Value;

use crate::coordinator::{AppCoordinator, ShellEffect};
use crate::snooze_waker::wait_after;

pub const WATCH_SCRIPT: &str = include_str!("../assets/reader/watch.js");
pub const BASELINES: &str = "watched-pages.json";
pub const MOST_BASELINE_BYTES: usize = 16 * 1024 * 1024;
pub const NOTICE_PREFIX: &str = "watch:";
const LOAD_WAIT: Duration = Duration::from_secs(45);
const LOAD_START: Duration = Duration::from_secs(1);
const SETTLE: Duration = Duration::from_millis(2500);
const POLL: Duration = Duration::from_millis(500);

#[derive(Debug, Default, Deserialize)]
struct PageReading {
    #[serde(default)]
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    lines: Vec<String>,
    #[serde(default)]
    price: Option<Price>,
}

pub fn reading_of(value: &Value) -> Option<(Snapshot, String)> {
    let reading: PageReading = serde_json::from_str(value.as_str()?).ok()?;
    if reading.url.is_empty() {
        return None;
    }
    Some((
        Snapshot::of_page(&reading.url, &reading.lines, reading.price),
        reading.title,
    ))
}

type Reading = Option<(Snapshot, String)>;

#[derive(Default)]
struct Baselines {
    loaded: bool,
    pages: HashMap<String, Snapshot>,
}

struct Shared {
    coordinator: Weak<AppCoordinator>,
    data_dir: Option<PathBuf>,
    plan: Mutex<Plan>,
    checking: AtomicBool,
    finished: Mutex<Vec<(TabId, Reading)>>,
    baselines: Mutex<Baselines>,
    watched: Mutex<Option<HashSet<TabId>>>,
    hosts: Mutex<Vec<String>>,
    stopped: Mutex<bool>,
    wake: Condvar,
}

pub struct PageWatcher {
    shared: Arc<Shared>,
}

impl Drop for PageWatcher {
    fn drop(&mut self) {
        *self.shared.stopped.lock() = true;
        self.shared.wake.notify_all();
    }
}

impl Shared {
    fn load_baselines(&self, baselines: &mut Baselines) {
        if baselines.loaded {
            return;
        }
        baselines.loaded = true;
        let Some(dir) = &self.data_dir else {
            return;
        };
        if let Ok(Some(bytes)) = DataDir::new(dir).read(BASELINES, MOST_BASELINE_BYTES) {
            baselines.pages = serde_json::from_slice(&bytes).unwrap_or_default();
        }
    }

    fn save_baselines(&self, baselines: &Baselines) {
        let Some(dir) = &self.data_dir else {
            return;
        };
        let Ok(bytes) = serde_json::to_vec(&baselines.pages) else {
            return;
        };
        if let Err(problem) = DataDir::new(dir).write_atomic(BASELINES, &bytes) {
            log::warn!("watched pages couldn't be saved: {problem}");
        }
    }

    fn settle(&self, coordinator: &AppCoordinator) {
        let finished: Vec<(TabId, Reading)> = std::mem::take(&mut *self.finished.lock());
        if finished.is_empty() {
            return;
        }
        let state = coordinator.store().snapshot();
        let now = now_ms();
        let mut notices = Vec::new();
        {
            let mut baselines = self.baselines.lock();
            self.load_baselines(&mut baselines);
            for (tab, reading) in finished {
                let Some((snapshot, title)) = reading else {
                    if let Some(every) = page_watch::every(&state, &tab) {
                        self.plan.lock().retry_soon(&tab, every, now);
                    }
                    continue;
                };
                let old = baselines.pages.get(tab.as_str());
                if let Some(change) = old.and_then(|old| page_watch::compare(old, &snapshot)) {
                    notices.push((tab.clone(), title, change));
                }
                let next = page_watch::next_baseline(old, snapshot);
                baselines.pages.insert(tab.to_string(), next);
            }
            baselines
                .pages
                .retain(|id, _| state.settings.watched_tabs.contains_key(id));
            self.save_baselines(&baselines);
        }
        for (tab, title, change) in notices {
            coordinator.post(move |c| c.notice_watched_change(&tab, &title, &change));
        }
    }

    fn note_watched(
        &self,
        coordinator: &AppCoordinator,
        watched: HashSet<TabId>,
        hosts: Vec<String>,
    ) {
        let added = {
            let mut known = self.watched.lock();
            let added = known
                .as_ref()
                .is_some_and(|known| watched.iter().any(|tab| !known.contains(tab)));
            *known = Some(watched);
            added
        };
        if added {
            coordinator.post(|c| c.ensure_notification_permission(None));
        }
        let moved = {
            let mut kept = self.hosts.lock();
            let moved = *kept != hosts;
            *kept = hosts;
            moved
        };
        if moved {
            coordinator.post(|c| c.push_memory_saver());
        }
    }

    fn check(self: &Arc<Self>) -> Option<Duration> {
        let coordinator = self.coordinator.upgrade()?;
        self.settle(&coordinator);
        let now = now_ms();
        let (turn, watched, hosts) = coordinator.store().read(|state| {
            let watched: HashSet<TabId> = state
                .settings
                .watched_tabs
                .keys()
                .filter(|id| state.tab(id).is_some())
                .map(|id| TabId::new(id.clone()))
                .collect();
            (
                self.plan.lock().turn(state, now),
                watched,
                page_watch::watched_hosts(state),
            )
        });
        self.note_watched(&coordinator, watched, hosts);
        if let Some(tab) = turn.due.first().cloned()
            && !self.checking.swap(true, Ordering::AcqRel)
        {
            self.plan.lock().checked(&tab, now);
            let me = Arc::clone(self);
            coordinator.post(move |c| {
                c.check_watched_page(
                    tab.clone(),
                    Box::new(move |reading| {
                        me.finished.lock().push((tab, reading));
                        me.checking.store(false, Ordering::Release);
                        me.wake.notify_all();
                    }),
                );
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

pub fn start(coordinator: &AppCoordinator) -> Option<PageWatcher> {
    let shared = Arc::new(Shared {
        coordinator: coordinator.weak(),
        data_dir: coordinator.config.data_dir.clone(),
        plan: Mutex::new(Plan::default()),
        checking: AtomicBool::new(false),
        finished: Mutex::new(Vec::new()),
        baselines: Mutex::new(Baselines::default()),
        watched: Mutex::new(None),
        hosts: Mutex::new(Vec::new()),
        stopped: Mutex::new(false),
        wake: Condvar::new(),
    });
    let runner = Arc::clone(&shared);
    let spawned =
        crate::counted::thread_under("ardia-page-watcher", crate::counted::token(), move || {
            runner.run()
        });
    if let Err(problem) = spawned {
        log::warn!("watched pages can't be checked: {problem}");
        return None;
    }
    Some(PageWatcher { shared })
}

async fn read_watched_page(me: Weak<AppCoordinator>, tab: TabId) -> Reading {
    let (clock, reloaded) = {
        let coordinator = me.upgrade()?;
        (coordinator.clock(), coordinator.start_watch_check(&tab)?)
    };
    if reloaded {
        let _ = clock.sleep("page-watch-load", LOAD_START).await;
        let deadline = clock.now() + LOAD_WAIT;
        while !me.upgrade()?.watched_page_ready(&tab) {
            if clock.now() >= deadline {
                ardia_telemetry::counts::count("page_watch_loads_timed_out");
                return None;
            }
            let _ = clock.sleep("page-watch-load", POLL).await;
        }
        let _ = clock.sleep("page-watch-settle", SETTLE).await;
    }
    let (engine, engine_tab, world) = {
        let coordinator = me.upgrade()?;
        let engine = coordinator.engine()?;
        let engine_tab = coordinator.engine_tab(&tab)?;
        let world = coordinator.reader_world(engine_tab);
        (engine, engine_tab, world)
    };
    let (value, world) =
        crate::reader::evaluate_in_world(engine.as_ref(), engine_tab, world, WATCH_SCRIPT).await;
    me.upgrade()?.keep_reader_world(engine_tab, world);
    let reading = value.as_ref().and_then(reading_of);
    ardia_telemetry::counts::count(if reading.is_some() {
        "page_watch_checks"
    } else {
        "page_watch_unread"
    });
    reading
}

impl AppCoordinator {
    pub(crate) fn check_watched_page(&self, tab: TabId, done: Box<dyn FnOnce(Reading) + Send>) {
        let me = self.weak();
        self.spawn(async move {
            done(read_watched_page(me, tab).await);
        });
    }

    fn start_watch_check(&self, tab: &TabId) -> Option<bool> {
        let state = self.store().snapshot();
        let listed = state.tab(tab.as_str())?;
        if !page_watch::can_watch(listed) || page_watch::minutes(&state, tab).is_none() {
            return None;
        }
        let awake =
            listed.page.has_page() && !listed.live.discarded && listed.live.engine_tab_id.is_some();
        if awake && !listed.live.loading && self.person_sees_tab(tab) {
            return Some(false);
        }
        if awake {
            self.send(HostCommand::Reload(tab.clone(), false));
        } else {
            self.mark_page_awake(listed);
        }
        Some(true)
    }

    fn watched_page_ready(&self, tab: &TabId) -> bool {
        self.store().snapshot().tab(tab.as_str()).is_some_and(|t| {
            t.page.has_page()
                && !t.live.loading
                && !t.live.discarded
                && t.live.engine_tab_id.is_some()
        })
    }

    pub(crate) fn notice_watched_change(&self, tab: &TabId, title: &str, change: &Change) {
        if self.config.background || self.person_sees_tab(tab) {
            return;
        }
        let (heading, body) = page_watch::notice(title, change);
        let note = crate::notifications::RichNotification {
            id: format!("{NOTICE_PREFIX}{tab}"),
            title: heading,
            body,
            dismissible: true,
            info: vec![("tabId".to_owned(), tab.to_string())],
            ..Default::default()
        };
        let weak = self.weak();
        self.web_notifier().allows_posts(Box::new(move |allowed| {
            if !allowed {
                ardia_telemetry::counts::count("page_watch_notices_blocked");
                return;
            }
            let Some(c) = weak.upgrade() else {
                return;
            };
            c.post(move |c| {
                ardia_telemetry::counts::count("page_watch_notices");
                c.web_notifier().post_rich(&note);
            });
        }));
    }

    pub(crate) fn open_watch_notice(
        &self,
        response: &crate::notifications::NotificationResponse,
        activate: impl FnOnce(&str),
    ) {
        if response.action != "click" {
            return;
        }
        let state = self.store().snapshot();
        let Some((tab, window)) = response
            .info
            .iter()
            .find(|(key, _)| key == "tabId")
            .and_then(|(_, tab)| state.tab(tab))
            .map(|tab| (tab.id.clone(), tab.window_id.clone()))
        else {
            return;
        };
        ardia_telemetry::counts::count("page_watch_notice_clicks");
        self.dispatch_quietly(Action::ActivateTab { tab });
        activate(&response.action);
        self.effect(ShellEffect::ActivateNotification {
            window,
            token: response.activation_token.clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_reading_becomes_a_snapshot_and_a_bad_one_is_ignored() {
        let answer = serde_json::json!({
            "url": "https://shop.example/laptop",
            "title": "Acer Swift Go 14",
            "lines": ["Acer Swift Go 14", "3 hours ago", "Add to cart"],
            "price": {"amount": 115990.0, "text": "₹1,15,990"},
        })
        .to_string();
        let (snapshot, title) = reading_of(&Value::String(answer)).unwrap();
        assert_eq!(title, "Acer Swift Go 14");
        assert_eq!(snapshot.lines, vec!["Acer Swift Go 14", "Add to cart"]);
        assert_eq!(snapshot.price.unwrap().amount, 115_990.0);
        assert!(reading_of(&Value::Null).is_none());
        assert!(reading_of(&Value::String("{}".into())).is_none());
    }

    #[test]
    fn the_page_script_reports_its_answer_as_text() {
        assert!(WATCH_SCRIPT.trim_end().ends_with("})()"));
        assert!(WATCH_SCRIPT.contains("return JSON.stringify({ url: location.href"));
    }
}
