use ardia_state::BrowserState;
use ardia_state::model::Millis;
use ardia_state::snooze::{self, SnoozedTab};
use ardia_state::tabs::Tab;
use chrono::{DateTime, Datelike, Local, TimeDelta, TimeZone, Timelike};

use crate::msg::Msg;
use crate::popovers::context_menu::{MenuEntry, MenuItem, sections};
use crate::primitives::icons::Icon;

pub const MORNING_HOUR: u32 = 8;
pub const EVENING_HOUR: u32 = 18;
pub const LATER_HOURS: i64 = 3;
const TITLE_CHARS: usize = 48;
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone, Debug, PartialEq)]
pub struct SnoozeChoice {
    pub key: &'static str,
    pub title: &'static str,
    pub wake_at: Millis,
}

fn on_day<Tz: TimeZone>(now: &DateTime<Tz>, days: i64, hour: u32) -> Option<Millis> {
    let day = now
        .date_naive()
        .checked_add_signed(TimeDelta::try_days(days)?)?;
    let at = day.and_hms_opt(hour, 0, 0)?;
    now.timezone()
        .from_local_datetime(&at)
        .earliest()
        .map(|at| at.timestamp_millis())
}

pub fn choices<Tz: TimeZone>(now: &DateTime<Tz>) -> Vec<SnoozeChoice> {
    let mut out = vec![SnoozeChoice {
        key: "snoozeLater",
        title: "In 3 Hours",
        wake_at: now.timestamp_millis() + LATER_HOURS * 3_600_000,
    }];
    let mut add = |key, title, wake_at: Option<Millis>| {
        if let Some(wake_at) = wake_at {
            out.push(SnoozeChoice {
                key,
                title,
                wake_at,
            });
        }
    };
    if now.hour() + 1 < EVENING_HOUR {
        add(
            "snoozeEvening",
            "This Evening at 6 PM",
            on_day(now, 0, EVENING_HOUR),
        );
    }
    add(
        "snoozeTomorrow",
        "Tomorrow at 8 AM",
        on_day(now, 1, MORNING_HOUR),
    );
    let weekday = i64::from(now.weekday().num_days_from_monday());
    if weekday <= 3 {
        add(
            "snoozeWeekend",
            "Saturday at 8 AM",
            on_day(now, 5 - weekday, MORNING_HOUR),
        );
    }
    if weekday < 6 {
        add(
            "snoozeNextWeek",
            "Next Monday at 8 AM",
            on_day(now, 7 - weekday, MORNING_HOUR),
        );
    }
    out
}

pub fn snooze_entry(state: &BrowserState, tabs: &[&Tab]) -> Option<MenuEntry> {
    snooze_entry_at(state, tabs, &Local::now())
}

pub fn snooze_entry_at<Tz: TimeZone>(
    state: &BrowserState,
    tabs: &[&Tab],
    now: &DateTime<Tz>,
) -> Option<MenuEntry> {
    if !tabs.iter().any(|tab| snooze::can_snooze(state, tab)) {
        return None;
    }
    let items = choices(now)
        .into_iter()
        .map(|choice| {
            MenuItem::new(choice.key, choice.title)
                .msg(Msg::Stores(snooze::snooze(state, tabs, choice.wake_at)))
                .entry()
        })
        .collect();
    Some(MenuEntry::submenu(
        "snooze",
        "Snooze",
        Some(Icon::Clock),
        items,
    ))
}

fn hour_text(hour: u32, minute: u32) -> String {
    let (twelve, half) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    if minute == 0 {
        format!("{twelve} {half}")
    } else {
        format!("{twelve}:{minute:02} {half}")
    }
}

pub fn when_text<Tz: TimeZone>(now: &DateTime<Tz>, wake_at: Millis) -> String {
    let Some(at) = now.timezone().timestamp_millis_opt(wake_at).single() else {
        return String::new();
    };
    let time = hour_text(at.hour(), at.minute());
    let days = (at.date_naive() - now.date_naive()).num_days();
    match days {
        ..=0 => format!("Today {time}"),
        1 => format!("Tomorrow {time}"),
        2..=6 => format!(
            "{} {time}",
            WEEKDAYS[at.weekday().num_days_from_monday() as usize]
        ),
        _ => format!("{} {}", MONTHS[at.month0() as usize], at.day()),
    }
}

fn shown_title(entry: &SnoozedTab) -> String {
    let title = entry.title.trim();
    let title = if title.is_empty() {
        ardia_state::omnibox::url::display_host(&ardia_state::omnibox::url::host_of(&entry.url))
    } else {
        title.to_owned()
    };
    if title.chars().count() <= TITLE_CHARS {
        return title;
    }
    let cut: String = title.chars().take(TITLE_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

pub fn snoozed_entry(state: &BrowserState) -> Option<MenuEntry> {
    snoozed_entry_at(state, &Local::now())
}

pub fn snoozed_entry_at<Tz: TimeZone>(
    state: &BrowserState,
    now: &DateTime<Tz>,
) -> Option<MenuEntry> {
    let list = &state.settings.snoozed_tabs;
    if list.is_empty() || snooze::waking_window(state).is_none() {
        return None;
    }
    let mut order: Vec<usize> = (0..list.len()).collect();
    order.sort_by_key(|&i| list[i].wake_at);
    let rows = order
        .into_iter()
        .map(|i| {
            let entry = &list[i];
            MenuItem::new(
                format!("wakeSnoozed:{i}"),
                format!("{} · {}", shown_title(entry), when_text(now, entry.wake_at)),
            )
            .verbatim()
            .msg(Msg::Stores(snooze::wake_now(state, i)))
            .entry()
        })
        .collect();
    let all = vec![
        MenuItem::new("wakeAllSnoozed", "Open All Now")
            .msg(Msg::Stores(snooze::wake_all(state)))
            .entry(),
    ];
    Some(MenuEntry::submenu(
        "snoozedTabs",
        "Snoozed Tabs",
        Some(Icon::Clock),
        sections(vec![rows, all]),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, NaiveDate};

    fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<FixedOffset> {
        let zone = FixedOffset::east_opt(5 * 3600 + 1800).expect("a zone");
        let naive = NaiveDate::from_ymd_opt(year, month, day)
            .and_then(|d| d.and_hms_opt(hour, minute, 0))
            .expect("a time");
        zone.from_local_datetime(&naive).single().expect("one time")
    }

    fn keys(now: &DateTime<FixedOffset>) -> Vec<&'static str> {
        choices(now).iter().map(|c| c.key).collect()
    }

    #[test]
    fn a_weekday_morning_offers_every_choice_at_the_right_hour() {
        let now = at(2026, 12, 16, 9, 30);
        assert_eq!(now.weekday(), chrono::Weekday::Wed);
        let all = choices(&now);
        assert_eq!(
            keys(&now),
            [
                "snoozeLater",
                "snoozeEvening",
                "snoozeTomorrow",
                "snoozeWeekend",
                "snoozeNextWeek"
            ]
        );
        let wakes: Vec<DateTime<FixedOffset>> = all
            .iter()
            .map(|c| {
                now.timezone()
                    .timestamp_millis_opt(c.wake_at)
                    .single()
                    .expect("a wake time")
            })
            .collect();
        assert_eq!(wakes[0], at(2026, 12, 16, 12, 30));
        assert_eq!(wakes[1], at(2026, 12, 16, 18, 0));
        assert_eq!(wakes[2], at(2026, 12, 17, 8, 0));
        assert_eq!(wakes[3], at(2026, 12, 19, 8, 0));
        assert_eq!(wakes[4], at(2026, 12, 21, 8, 0));
    }

    #[test]
    fn late_fridays_and_sundays_drop_the_choices_that_would_repeat() {
        let friday = at(2026, 12, 18, 20, 0);
        assert_eq!(
            keys(&friday),
            ["snoozeLater", "snoozeTomorrow", "snoozeNextWeek"]
        );
        let sunday = at(2026, 12, 20, 10, 0);
        assert_eq!(
            keys(&sunday),
            ["snoozeLater", "snoozeEvening", "snoozeTomorrow"]
        );
        let late = at(2026, 12, 16, 17, 10);
        assert!(!keys(&late).contains(&"snoozeEvening"));
    }

    #[test]
    fn wake_times_read_as_today_tomorrow_a_weekday_or_a_date() {
        let now = at(2026, 12, 16, 9, 30);
        let ms = |t: DateTime<FixedOffset>| t.timestamp_millis();
        assert_eq!(when_text(&now, ms(at(2026, 12, 16, 18, 0))), "Today 6 PM");
        assert_eq!(when_text(&now, ms(at(2026, 12, 17, 8, 0))), "Tomorrow 8 AM");
        assert_eq!(when_text(&now, ms(at(2026, 12, 19, 8, 0))), "Sat 8 AM");
        assert_eq!(
            when_text(&now, ms(at(2026, 12, 16, 12, 45))),
            "Today 12:45 PM"
        );
        assert_eq!(when_text(&now, ms(at(2027, 1, 4, 8, 0))), "Jan 4");
    }

    #[test]
    fn long_titles_end_in_an_ellipsis_and_empty_ones_show_the_host() {
        let entry = SnoozedTab {
            url: "https://www.example.com/a".to_owned(),
            title: String::new(),
            wake_at: 1,
            profile_id: None,
        };
        assert_eq!(shown_title(&entry), "example.com");
        let long = SnoozedTab {
            title: "x".repeat(80),
            ..entry
        };
        let shown = shown_title(&long);
        assert_eq!(shown.chars().count(), TITLE_CHARS);
        assert!(shown.ends_with('…'));
    }
}
