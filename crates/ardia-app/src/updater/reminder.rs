use std::sync::Arc;
use std::time::Duration;

use ardia_ui::host::PendingUpdate;

use super::{build_configured, pending_update, platform, retries_stopped, set_pending};
use crate::coordinator::AppCoordinator;

pub const SOURCE: &str =
    "https://raw.githubusercontent.com/ardia-browser/ardia/main/engine/patches/build/env.sh";
pub const VERSION_SOURCE: &str =
    "https://raw.githubusercontent.com/ardia-browser/ardia/main/version.env";
pub const CHECKED_KEY: &str = "LuciusUpdateCheckedAt";
pub const PUBLISHED_KEY: &str = "LuciusUpdatePublished";
pub const RELEASED_KEY: &str = "LuciusUpdateReleased";
pub const QUIET_KEY: &str = "LuciusUpdateQuietUntil";
pub const RELEASE_QUIET_KEY: &str = "LuciusUpdateReleaseQuietUntil";
pub const ENGINE: &str = "Chromium";
pub const BROWSER: &str = "Ardia";
pub const DUE_TITLE: &str = "A security update is ready for Lucius";
pub const DUE_DETAIL: &str = "It brings in the latest Chromium security fixes and keeps all your changes.\n\nTo get it, open the Lucius project in your coding agent and say “update Lucius”. Lucius will remind you again in three days.";
pub const RELEASE_TITLE: &str = "A new version of Ardia is out";
pub const RELEASE_DETAIL: &str = "It has new features and fixes that Lucius doesn't have yet. Updating keeps all your changes.\n\nTo get it, open the Lucius project in your coding agent and say “update Lucius”. Lucius will remind you again in a week.";

const DAY: i64 = 24 * 60 * 60;
const QUIET_FOR: i64 = 3 * DAY;
const RELEASE_QUIET_FOR: i64 = 7 * DAY;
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

fn numbers(version: &str) -> Option<([u32; 3], bool)> {
    let (numbers, preview) = match version.split_once('-') {
        Some((numbers, _)) => (numbers, true),
        None => (version, false),
    };
    let parts: Option<Vec<u32>> = numbers.split('.').map(|part| part.parse().ok()).collect();
    Some((parts?.try_into().ok()?, preview))
}

pub fn released_version(script: &str) -> Option<String> {
    let version = script
        .lines()
        .find_map(|line| line.trim().strip_prefix("ARDIA_VERSION="))?;
    let ([major, minor, patch], preview) = numbers(version.trim())?;
    let patch = patch.checked_sub(u32::from(preview))?;
    Some(format!("{major}.{minor}.{patch}"))
}

pub fn newer_release(theirs: &str, ours: &str) -> bool {
    matches!((numbers(theirs), numbers(ours)), (Some((theirs, _)), Some((ours, _))) if theirs > ours)
}

pub fn due(published: Option<&str>, ours: &str, quiet_until: i64, now: i64) -> Option<String> {
    published
        .filter(|published| newer(published, ours) && now >= quiet_until)
        .map(|published| format!("{ENGINE} {published}"))
}

pub fn release_due(
    released: Option<&str>,
    ours: &str,
    quiet_until: i64,
    now: i64,
) -> Option<String> {
    released
        .filter(|released| newer_release(released, ours) && now >= quiet_until)
        .map(|released| format!("{BROWSER} {released}"))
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
        let again = [QUIET_KEY, RELEASE_QUIET_KEY]
            .into_iter()
            .filter_map(saved_time)
            .map(|until| until - now)
            .filter(|quiet| *quiet > 0)
            .fold(wait, i64::min);
        return platform::later(Duration::from_secs(again as u64), move || look(me));
    }
    let started =
        crate::counted::thread_under("lucius-update-look", crate::counted::token(), move || {
            let published = fetch(SOURCE, published_version);
            let released = fetch(VERSION_SOURCE, released_version);
            platform::later(Duration::ZERO, move || settle(me, published, released));
        });
    if let Err(problem) = started {
        log::warn!("[updater] couldn't look for a newer Chromium: {problem}");
    }
}

fn fetch(source: &str, read: impl Fn(&str) -> Option<String>) -> Option<String> {
    let transport = crate::net::shared()?;
    let reply = transport.send("GET", source, &[], None).ok()?;
    reply.ok().then(|| read(&reply.text())).flatten()
}

fn settle(
    me: std::sync::Weak<AppCoordinator>,
    published: Option<String>,
    released: Option<String>,
) {
    if let Some(released) = released {
        log::info!("[updater] the latest {BROWSER} is {released}");
        platform::set_default_string(RELEASED_KEY, &released);
    }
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
    let now = platform::now_secs();
    let offered = due(
        platform::default_string(PUBLISHED_KEY).as_deref(),
        &ours,
        saved_time(QUIET_KEY).unwrap_or(0),
        now,
    )
    .or_else(|| {
        release_due(
            platform::default_string(RELEASED_KEY).as_deref(),
            &crate::system_probe::app_version()?,
            saved_time(RELEASE_QUIET_KEY).unwrap_or(0),
            now,
        )
    });
    set_pending(offered.map(PendingUpdate::available));
}

pub(super) fn pressed(background: bool) -> bool {
    let Some(update) = pending_update() else {
        return false;
    };
    let (key, quiet_for, title, detail) = if update.version.starts_with(ENGINE) {
        (QUIET_KEY, QUIET_FOR, DUE_TITLE, DUE_DETAIL)
    } else if update.version.starts_with(BROWSER) {
        (
            RELEASE_QUIET_KEY,
            RELEASE_QUIET_FOR,
            RELEASE_TITLE,
            RELEASE_DETAIL,
        )
    } else {
        return false;
    };
    if background {
        return true;
    }
    let until = platform::now_secs() + quiet_for;
    platform::set_default_string(key, &until.to_string());
    set_pending(None);
    platform::show_notice(title, detail);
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
    fn a_new_ardia_release_shows_once_it_is_out_and_previews_do_not() {
        let read = |version: &str| released_version(&format!("ARDIA_VERSION={version}\nX=1\n"));
        assert_eq!(read("0.2.53").as_deref(), Some("0.2.53"));
        assert_eq!(read("0.2.54-nightly.2").as_deref(), Some("0.2.53"));
        assert_eq!(read("0.3.0-nightly.1"), None);
        assert_eq!(released_version("404: Not Found"), None);
        let ours = "0.2.52-nightly.7";
        assert_eq!(release_due(Some("0.2.52"), ours, 0, 10), None);
        assert_eq!(
            release_due(Some("0.2.53"), ours, 0, 10).as_deref(),
            Some("Ardia 0.2.53")
        );
        assert_eq!(release_due(Some("0.2.53"), ours, 11, 10), None);
    }

    #[test]
    fn ardia_is_asked_once_a_day() {
        assert_eq!(next_check(None, 100), 0);
        assert_eq!(next_check(Some(100), 100), DAY);
        assert_eq!(next_check(Some(100), 100 + DAY), 0);
        assert_eq!(next_check(Some(500), 100), 0);
    }
}
