use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::model::Millis;
use crate::settings::SettingsPatch;
use crate::state::BrowserState;
use crate::tabs::Tab;
use crate::{Action, TabId};

pub const KEY: &str = "watchedTabs";
pub const MAX_TABS: usize = 50;
pub const SHORTEST_MINUTES: f64 = 15.0;
pub const LONGEST_MINUTES: f64 = 7.0 * 24.0 * 60.0;
pub const CHOICES: [(u32, &str); 4] = [
    (15, "Every 15 Minutes"),
    (60, "Every Hour"),
    (360, "Every 6 Hours"),
    (1440, "Every Day"),
];
pub const MOST_LINES: usize = 800;
pub const LONGEST_LINE: usize = 300;
pub const SHOWN_LINES: usize = 3;
const MINUTE: Millis = 60_000;
const RETRY: Millis = MINUTE;

pub fn valid(tabs: &IndexMap<String, f64>) -> bool {
    tabs.len() <= MAX_TABS
        && tabs.values().all(|minutes| {
            minutes.is_finite() && (SHORTEST_MINUTES..=LONGEST_MINUTES).contains(minutes)
        })
}

pub fn can_watch(tab: &Tab) -> bool {
    let lower = tab.url.trim_start().to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://")) && !tab.is_incognito()
}

pub fn minutes(state: &BrowserState, tab: &TabId) -> Option<u32> {
    state
        .settings
        .watched_tabs
        .get(tab.as_str())
        .map(|minutes| minutes.round() as u32)
}

pub fn every(state: &BrowserState, tab: &TabId) -> Option<Millis> {
    minutes(state, tab).map(|minutes| Millis::from(minutes) * MINUTE)
}

pub fn set_minutes(state: &BrowserState, tab: &TabId, minutes: Option<u32>) -> Action {
    let mut kept: IndexMap<String, f64> = state
        .settings
        .watched_tabs
        .iter()
        .filter(|(id, _)| state.tab(id).is_some())
        .map(|(id, every)| (id.clone(), *every))
        .collect();
    match minutes {
        Some(minutes) => {
            kept.insert(tab.as_str().to_owned(), f64::from(minutes));
        }
        None => {
            kept.shift_remove(tab.as_str());
        }
    }
    Action::UpdateSettings {
        patch: SettingsPatch::new().set(KEY, kept),
        from_sync: false,
    }
}

pub fn line(state: &BrowserState, tab: &TabId) -> Option<String> {
    let minutes = minutes(state, tab)?;
    Some(match minutes {
        60 => "Watching for changes every hour".to_owned(),
        1440 => "Watching for changes every day".to_owned(),
        n if n % 60 == 0 => format!("Watching for changes every {} hours", n / 60),
        n => format!("Watching for changes every {n} minutes"),
    })
}

pub fn watched_hosts(state: &BrowserState) -> Vec<String> {
    let mut hosts: Vec<String> = state
        .settings
        .watched_tabs
        .keys()
        .filter_map(|id| state.tab(id))
        .filter_map(|tab| host_of(&tab.url))
        .collect();
    hosts.sort();
    hosts.dedup();
    hosts
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = host.split(':').next()?.to_ascii_lowercase();
    (!host.is_empty()).then_some(host)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Price {
    pub amount: f64,
    #[serde(default)]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub url: String,
    #[serde(default)]
    pub lines: Vec<String>,
    #[serde(default)]
    pub price: Option<Price>,
}

impl Snapshot {
    pub fn of_page(url: &str, raw: &[String], price: Option<Price>) -> Snapshot {
        let mut seen = HashSet::new();
        let lines = raw
            .iter()
            .map(|line| squeezed(line))
            .filter(|line| !noise(line))
            .map(|line| clipped(line, LONGEST_LINE))
            .filter(|line| seen.insert(line.clone()))
            .take(MOST_LINES)
            .collect();
        let price = price.filter(|p| p.amount.is_finite() && p.amount > 0.0);
        Snapshot {
            url: url.to_owned(),
            lines,
            price,
        }
    }
}

fn squeezed(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clipped(line: String, most: usize) -> String {
    match line.char_indices().nth(most) {
        Some((cut, _)) => line[..cut].to_owned(),
        None => line,
    }
}

pub fn noise(line: &str) -> bool {
    let letters = line.chars().filter(|c| c.is_alphabetic()).count();
    if letters < 3 {
        return true;
    }
    let lower = line.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    words.len() <= 6
        && (words.last() == Some(&"ago")
            || lower.contains("just now")
            || words.first() == Some(&"updated")
            || words.first() == Some(&"posted"))
}

fn shape(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_number = false;
    for c in line.chars() {
        let digit = c.is_ascii_digit();
        let joins = in_number && matches!(c, ',' | '.');
        if digit && !in_number {
            out.push('#');
        }
        if !digit && !joins {
            out.push(c);
        }
        in_number = digit || joins;
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Price { from: Price, to: Price },
    Priced { to: Price },
    Text { added: Vec<String> },
}

pub fn compare(old: &Snapshot, new: &Snapshot) -> Option<Change> {
    if old.url != new.url {
        return None;
    }
    match (&old.price, &new.price) {
        (Some(from), Some(to)) => {
            let moved = (from.amount - to.amount).abs() >= 0.01;
            return moved.then(|| Change::Price {
                from: from.clone(),
                to: to.clone(),
            });
        }
        (None, Some(to)) => return Some(Change::Priced { to: to.clone() }),
        (Some(_), None) => return None,
        (None, None) => {}
    }
    let before: HashSet<String> = old.lines.iter().map(|line| shape(line)).collect();
    let added: Vec<String> = new
        .lines
        .iter()
        .filter(|line| !before.contains(&shape(line)))
        .cloned()
        .collect();
    (!added.is_empty()).then_some(Change::Text { added })
}

pub fn next_baseline(old: Option<&Snapshot>, new: Snapshot) -> Snapshot {
    match old {
        Some(old) if old.url == new.url && old.price.is_some() && new.price.is_none() => {
            old.clone()
        }
        _ => new,
    }
}

fn shown_price(price: &Price) -> String {
    if price.text.trim().is_empty() {
        format!("{:.2}", price.amount)
    } else {
        price.text.trim().to_owned()
    }
}

pub fn notice(title: &str, change: &Change) -> (String, String) {
    let page = clipped(squeezed(title), 60);
    let page = if page.is_empty() {
        "A page you watch".to_owned()
    } else {
        page
    };
    match change {
        Change::Price { from, to } => {
            let percent = ((to.amount - from.amount) / from.amount * 100.0).round() + 0.0;
            let direction = if to.amount < from.amount {
                "Price dropped"
            } else {
                "Price went up"
            };
            (
                format!("{direction}: {page}"),
                format!(
                    "{} → {} ({}{}%)",
                    shown_price(from),
                    shown_price(to),
                    if percent > 0.0 { "+" } else { "" },
                    percent
                ),
            )
        }
        Change::Priced { to } => (format!("{page} now shows a price"), shown_price(to)),
        Change::Text { added } => {
            let mut body: Vec<String> = added
                .iter()
                .take(SHOWN_LINES)
                .map(|line| clipped(line.clone(), 120))
                .collect();
            if added.len() > SHOWN_LINES {
                body.push(format!("and {} more", added.len() - SHOWN_LINES));
            }
            (format!("{page} changed"), body.join("\n"))
        }
    }
}

#[derive(Debug, Default)]
pub struct Plan {
    last: HashMap<TabId, Millis>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Turn {
    pub due: Vec<TabId>,
    pub next: Option<Millis>,
}

impl Plan {
    pub fn turn(&mut self, state: &BrowserState, now: Millis) -> Turn {
        let mut turn = Turn::default();
        let watched: Vec<(TabId, Millis)> = state
            .settings
            .watched_tabs
            .keys()
            .filter_map(|id| state.tab(id))
            .filter(|tab| can_watch(tab))
            .filter_map(|tab| every(state, &tab.id).map(|every| (tab.id.clone(), every)))
            .collect();
        self.last
            .retain(|id, _| watched.iter().any(|(watched, _)| watched == id));
        for (id, every) in watched {
            let due = self
                .last
                .get(&id)
                .map_or(now, |since| since.saturating_add(every));
            if due <= now {
                turn.due.push(id);
            }
            let at = due.max(now);
            turn.next = Some(turn.next.map_or(at, |next: Millis| next.min(at)));
        }
        turn
    }

    pub fn checked(&mut self, tab: &TabId, now: Millis) {
        self.last.insert(tab.clone(), now);
    }

    pub fn retry_soon(&mut self, tab: &TabId, every: Millis, now: Millis) {
        self.last
            .insert(tab.clone(), now.saturating_sub(every).saturating_add(RETRY));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NewTab;
    use crate::ids::IdGen;
    use crate::store::BrowserStore;
    use crate::windows::WindowKind;

    fn world(urls: &[&str]) -> (BrowserStore, Vec<TabId>) {
        let store = BrowserStore::in_memory(BrowserState::default(), IdGen::with_launch("w"));
        let window = store
            .dispatch(Action::OpenWindow {
                kind: WindowKind::Main,
                profile: None,
                url: None,
                frame: None,
            })
            .unwrap()
            .window
            .unwrap();
        let tabs = urls
            .iter()
            .map(|url| {
                store
                    .dispatch(Action::NewTab {
                        window: window.clone(),
                        tab: NewTab {
                            url: Some((*url).into()),
                            ..Default::default()
                        },
                    })
                    .unwrap()
                    .tab
                    .unwrap()
            })
            .collect();
        (store, tabs)
    }

    fn lines(all: &[&str]) -> Vec<String> {
        all.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn watching_is_set_per_tab_and_only_for_web_pages() {
        let (store, tabs) = world(&["https://jobs.example/?role=Product", "about:blank"]);
        let state = store.snapshot();
        assert!(can_watch(state.tab(tabs[0].as_str()).unwrap()));
        assert!(!can_watch(state.tab(tabs[1].as_str()).unwrap()));
        store
            .dispatch(set_minutes(&state, &tabs[0], Some(60)))
            .unwrap();
        let state = store.snapshot();
        assert_eq!(minutes(&state, &tabs[0]), Some(60));
        assert_eq!(
            line(&state, &tabs[0]).as_deref(),
            Some("Watching for changes every hour")
        );
        assert_eq!(watched_hosts(&state), vec!["jobs.example".to_owned()]);
        store.dispatch(set_minutes(&state, &tabs[0], None)).unwrap();
        assert_eq!(minutes(&store.snapshot(), &tabs[0]), None);
        assert!(!valid(&IndexMap::from([("t".to_owned(), 5.0)])));
        assert!(valid(&IndexMap::from([("t".to_owned(), 360.0)])));
    }

    #[test]
    fn the_first_check_is_at_once_then_each_interval_and_a_failure_retries_soon() {
        let (store, tabs) = world(&["https://a.example/"]);
        store
            .dispatch(set_minutes(&store.snapshot(), &tabs[0], Some(15)))
            .unwrap();
        let state = store.snapshot();
        let mut plan = Plan::default();
        let start = 1_000_000;
        assert_eq!(plan.turn(&state, start).due, vec![tabs[0].clone()]);
        plan.checked(&tabs[0], start);
        let turn = plan.turn(&state, start + 1);
        assert!(turn.due.is_empty());
        assert_eq!(turn.next, Some(start + 15 * MINUTE));
        assert_eq!(
            plan.turn(&state, start + 15 * MINUTE).due,
            vec![tabs[0].clone()]
        );
        plan.retry_soon(&tabs[0], 15 * MINUTE, start + 15 * MINUTE);
        assert_eq!(
            plan.turn(&state, start + 15 * MINUTE).next,
            Some(start + 16 * MINUTE)
        );
    }

    #[test]
    fn a_snapshot_keeps_real_lines_once_and_drops_counters_and_times() {
        let snapshot = Snapshot::of_page(
            "https://jobs.example/",
            &lines(&[
                "  Senior   Product Manager  ",
                "Senior Product Manager",
                "42",
                "Posted 3 days ago",
                "2 hours ago",
                "Updated just now",
                "",
                "Apply",
            ]),
            Some(Price {
                amount: f64::NAN,
                text: String::new(),
            }),
        );
        assert_eq!(snapshot.lines, lines(&["Senior Product Manager", "Apply"]));
        assert_eq!(snapshot.price, None);
    }

    #[test]
    fn new_lines_are_a_change_but_moving_numbers_are_not() {
        let url = "https://jobs.example/";
        let old = Snapshot::of_page(
            url,
            &lines(&["Product Manager at Acme", "1,204 results"]),
            None,
        );
        let counted = Snapshot::of_page(
            url,
            &lines(&["Product Manager at Acme", "1,219 results"]),
            None,
        );
        assert_eq!(compare(&old, &counted), None);
        let more = Snapshot::of_page(
            url,
            &lines(&[
                "Group Product Manager at Zeta",
                "Product Manager at Acme",
                "1,219 results",
            ]),
            None,
        );
        assert_eq!(
            compare(&old, &more),
            Some(Change::Text {
                added: lines(&["Group Product Manager at Zeta"])
            })
        );
        let moved = Snapshot::of_page("https://jobs.example/page/2", &old.lines, None);
        assert_eq!(compare(&old, &moved), None, "a new address starts over");
    }

    #[test]
    fn a_product_page_is_watched_by_its_price_alone() {
        let url = "https://shop.example/laptop";
        let price = |amount: f64, text: &str| Price {
            amount,
            text: text.into(),
        };
        let old = Snapshot::of_page(
            url,
            &lines(&["Acer Swift Go 14"]),
            Some(price(115_990.0, "₹1,15,990")),
        );
        let same = Snapshot::of_page(
            url,
            &lines(&["Acer Swift Go 14", "Customers also bought a bag"]),
            Some(price(115_990.0, "₹1,15,990")),
        );
        assert_eq!(compare(&old, &same), None);
        let cheaper = Snapshot::of_page(
            url,
            &lines(&["Acer Swift Go 14"]),
            Some(price(104_390.0, "₹1,04,390")),
        );
        let change = compare(&old, &cheaper).unwrap();
        assert_eq!(
            notice("Acer Swift Go 14 OLED", &change),
            (
                "Price dropped: Acer Swift Go 14 OLED".to_owned(),
                "₹1,15,990 → ₹1,04,390 (-10%)".to_owned()
            )
        );
        let sold_out = Snapshot::of_page(url, &lines(&["Sold Out"]), None);
        let back = compare(&sold_out, &cheaper).unwrap();
        assert_eq!(
            notice("Acer Swift Go 14", &back),
            (
                "Acer Swift Go 14 now shows a price".to_owned(),
                "₹1,04,390".to_owned()
            )
        );
        let unread = Snapshot::of_page(url, &lines(&["Something else"]), None);
        assert_eq!(
            compare(&old, &unread),
            None,
            "a price that couldn't be read"
        );
        assert_eq!(next_baseline(Some(&old), unread.clone()), old);
        assert_eq!(next_baseline(None, unread.clone()), unread);
        let dearer = compare(&cheaper, &old).unwrap();
        assert_eq!(notice("", &dearer).0, "Price went up: A page you watch");
        assert_eq!(notice("", &dearer).1, "₹1,04,390 → ₹1,15,990 (+11%)");
    }

    #[test]
    fn a_text_notice_shows_the_first_new_lines() {
        let change = Change::Text {
            added: lines(&["One", "Two", "Three", "Four", "Five"]),
        };
        assert_eq!(
            notice("Jobs · Employable", &change),
            (
                "Jobs · Employable changed".to_owned(),
                "One\nTwo\nThree\nand 2 more".to_owned()
            )
        );
    }
}
