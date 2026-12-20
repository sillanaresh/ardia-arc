use std::sync::Arc;
use std::time::Duration;

use ardia_ui::host::PendingUpdate;

use super::{build_configured, pending_update, platform, retries_stopped, set_pending};
use crate::coordinator::AppCoordinator;

pub const SOURCE: &str =
    "https://raw.githubusercontent.com/ardia-browser/ardia/main/engine/patches/build/env.sh";
pub const CHECKED_KEY: &str = "LuciusUpdateCheckedAt";
pub const PUBLISHED_KEY: &str = "LuciusUpdatePublished";
pub const QUIET_KEY: &str = "LuciusUpdateQuietUntil";
pub const ENGINE: &str = "Chromium";
pub const DUE_TITLE: &str = "A security update is ready for Lucius";
pub const DUE_DETAIL: &str = "It brings in the latest Chromium security fixes and keeps all your changes.\n\nTo get it, open the Lucius project in your coding agent and say “update Lucius”. Lucius will remind you again in three days.";

const DAY: i64 = 24 * 60 * 60;
const QUIET_FOR: i64 = 3 * DAY;
const RETRY_AFTER: i64 = 60 * 60;
const FIRST_LOOK: Duration = Duration::from_secs(60);

fn parts(version: &str) -> Option<Vec<u32>> {
    let parts: Option<Vec<u32>> = version.split('.').map(|part| part.parse().ok()).collect();
    parts.filter(|parts| parts.len() == 4)
}

pub fn published_version(script: &str) -> Option<String> {
    script
        .lines()
        .find_map(|line| line.trim().strip_prefix("export CHROMIUM_VERSION="))
        .map(|version| version.trim().trim_matches('"').to_owned())
        .filter(|version| parts(version).is_some())
}

pub fn newer(theirs: &str, ours: &str) -> bool {
    matches!((parts(theirs), parts(ours)), (Some(theirs), Some(ours)) if theirs > ours)
}

pub fn due(published: Option<&str>, ours: &str, quiet_until: i64, now: i64) -> Option<String> {
    published
        .filter(|published| newer(published, ours) && now >= quiet_until)
        .map(|published| format!("{ENGINE} {published}"))
}

pub fn next_check(checked_at: Option<i64>, now: i64) -> i64 {
    checked_at
        .filter(|at| *at <= now)
        .map_or(0, |at| (at + DAY - now).max(0))
}

fn saved_time(key: &str) -> Option<i64> {
    platform::default_string(key)?.parse().ok()
}

pub(super) fn start(coordinator: &AppCoordinator) {
    let config = coordinator.config();
    if config.scratch || config.background || build_configured() {
        return;
    }
    let me = coordinator.weak();
    platform::later(FIRST_LOOK, move || look(me));
}

fn look(me: std::sync::Weak<AppCoordinator>) {
    let Some(coordinator) = me.upgrade().filter(|_| !retries_stopped()) else {
        return;
    };
    show(&coordinator);
    let now = platform::now_secs();
    let wait = next_check(saved_time(CHECKED_KEY), now);
    if wait > 0 {
        let quiet = saved_time(QUIET_KEY).map_or(wait, |until| (until - now).clamp(1, DAY));
        let again = if quiet > 1 { wait.min(quiet) } else { wait };
        return platform::later(Duration::from_secs(again as u64), move || look(me));
    }
    let started =
        crate::counted::thread_under("lucius-update-look", crate::counted::token(), move || {
            let published = fetch();
            platform::later(Duration::ZERO, move || settle(me, published));
        });
    if let Err(problem) = started {
        log::warn!("[updater] couldn't look for a newer Chromium: {problem}");
    }
}

fn fetch() -> Option<String> {
    let transport = crate::net::shared()?;
    let reply = transport.send("GET", SOURCE, &[], None).ok()?;
    reply
        .ok()
        .then(|| published_version(&reply.text()))
        .flatten()
}

fn settle(me: std::sync::Weak<AppCoordinator>, published: Option<String>) {
    let Some(published) = published else {
        return platform::later(Duration::from_secs(RETRY_AFTER as u64), move || look(me));
    };
    log::info!("[updater] Ardia is on {ENGINE} {published}");
    platform::set_default_string(PUBLISHED_KEY, &published);
    platform::set_default_string(CHECKED_KEY, &platform::now_secs().to_string());
    look(me);
}

fn show(coordinator: &Arc<AppCoordinator>) {
    let Some(ours) = coordinator
        .engine()
        .and_then(|engine| engine.chromium_version().ok())
    else {
        return;
    };
    let offered = due(
        platform::default_string(PUBLISHED_KEY).as_deref(),
        &ours,
        saved_time(QUIET_KEY).unwrap_or(0),
        platform::now_secs(),
    );
    set_pending(offered.map(PendingUpdate::available));
}

pub(super) fn pressed(background: bool) -> bool {
    if !pending_update().is_some_and(|update| update.version.starts_with(ENGINE)) {
        return false;
    }
    if background {
        return true;
    }
    let until = platform::now_secs() + QUIET_FOR;
    platform::set_default_string(QUIET_KEY, &until.to_string());
    set_pending(None);
    platform::show_notice(DUE_TITLE, DUE_DETAIL);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: &str = "159.0.8154.112";

    #[test]
    fn the_published_version_is_read_from_ardias_build_settings() {
        let script = "#!/bin/bash\nexport FOO=1\nexport CHROMIUM_VERSION=160.0.8195.45\n";
        assert_eq!(published_version(script).as_deref(), Some("160.0.8195.45"));
        assert_eq!(published_version("export CHROMIUM_VERSION=soon"), None);
        assert_eq!(published_version("404: Not Found"), None);
    }

    #[test]
    fn a_reminder_shows_only_for_a_newer_chromium_and_keeps_quiet_after_a_press() {
        assert!(newer("159.0.8154.113", OURS) && newer("160.0.1.1", OURS));
        assert!(!newer(OURS, OURS) && !newer("99.0.9999.999", OURS));
        assert_eq!(
            due(Some("160.0.8195.45"), OURS, 0, 10).as_deref(),
            Some("Chromium 160.0.8195.45")
        );
        assert_eq!(due(Some("160.0.8195.45"), OURS, 11, 10), None);
        assert_eq!(due(Some(OURS), OURS, 0, 10), None);
        assert_eq!(due(None, OURS, 0, 10), None);
    }

    #[test]
    fn ardia_is_asked_once_a_day() {
        assert_eq!(next_check(None, 100), 0);
        assert_eq!(next_check(Some(100), 100), DAY);
        assert_eq!(next_check(Some(100), 100 + DAY), 0);
        assert_eq!(next_check(Some(500), 100), 0);
    }
}
