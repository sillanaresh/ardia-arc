use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ardia_state::omnibox::providers::{PluginProvider, ProviderRow};
use ardia_state::store::now_ms;
use ardia_state::{DataDir, TabId};
use ardia_ui::HighlightOutcome;
use futures::channel::oneshot;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::coordinator::AppCoordinator;

const SCRIPT: &str = include_str!("../assets/reader/highlight.js");
const FILE: &str = "highlights.json";
const MOST_FILE_BYTES: usize = 32 * 1024 * 1024;
const MOST_QUOTE_CHARACTERS: usize = 10_000;
const MOST_AROUND_CHARACTERS: usize = 64;
const MOST_ROWS: usize = 8;
const ROW_CHARACTERS: usize = 140;
const WHOLE_FRAGMENT_CHARACTERS: usize = 80;
const FRAGMENT_EDGE_WORDS: usize = 4;
const LEAST_PART_CHARACTERS: usize = 12;
const LATE_CONTENT: Duration = Duration::from_millis(1500);
pub const PROVIDER_ID: &str = "hook:ardia.highlights";
const PROVIDER_TITLE: &str = "Highlights";
const PROVIDER_KEYWORD: &str = "hl";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote {
    #[serde(default)]
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub suffix: String,
    #[serde(default)]
    pub at_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub profile: String,
    pub url: String,
    #[serde(default)]
    pub title: String,
    pub quotes: Vec<Quote>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    version: u32,
    pages: Vec<Page>,
}

#[derive(Debug, Default)]
pub struct Book {
    loaded: bool,
    pages: BTreeMap<String, Page>,
}

#[derive(Default)]
pub struct Shelf {
    book: Mutex<Book>,
    disk: Mutex<()>,
    unsaved: Mutex<Option<Vec<u8>>>,
}

pub fn page_url(url: &str) -> Option<&str> {
    let base = url.split('#').next().unwrap_or(url);
    (base.starts_with("https://") || base.starts_with("http://")).then_some(base)
}

pub fn page_key(profile: &str, url: &str) -> Option<String> {
    page_url(url).map(|base| format!("{profile}\u{1f}{base}"))
}

fn fragment_text(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"._~!*'()".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn fragment_url(url: &str, quote: &str) -> String {
    let base = page_url(url).unwrap_or(url);
    let words: Vec<&str> = quote.split_whitespace().collect();
    let directive = if quote.chars().count() <= WHOLE_FRAGMENT_CHARACTERS
        || words.len() <= FRAGMENT_EDGE_WORDS * 2
    {
        fragment_text(&words.join(" "))
    } else {
        let start = words[..FRAGMENT_EDGE_WORDS].join(" ");
        let end = words[words.len() - FRAGMENT_EDGE_WORDS..].join(" ");
        format!("{},{}", fragment_text(&start), fragment_text(&end))
    };
    format!("{base}#:~:text={directive}")
}

fn clipped(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(most).collect();
    out.push('…');
    out
}

pub fn markdown(page: &Page) -> String {
    let mut out = String::new();
    if !page.title.trim().is_empty() {
        out.push_str(&format!("# {}\n\n", page.title.trim()));
    }
    out.push_str(&format!("Source: {}\n", page.url));
    for quote in &page.quotes {
        out.push_str(&format!("\n> {}\n", quote.text.trim()));
    }
    out
}

impl Book {
    fn fill(&mut self, pages: Vec<Page>) {
        self.loaded = true;
        for page in pages {
            if let Some(key) = page_key(&page.profile, &page.url)
                && !page.quotes.is_empty()
            {
                self.pages.insert(key, page);
            }
        }
    }

    pub fn quotes(&self, key: &str) -> Vec<Quote> {
        self.pages
            .get(key)
            .map(|page| page.quotes.clone())
            .unwrap_or_default()
    }

    pub fn page(&self, key: &str) -> Option<&Page> {
        self.pages.get(key)
    }

    pub fn add(&mut self, profile: &str, url: &str, title: &str, quote: Quote) -> bool {
        let (Some(key), Some(base)) = (page_key(profile, url), page_url(url)) else {
            return false;
        };
        let page = self.pages.entry(key).or_insert_with(|| Page {
            profile: profile.to_owned(),
            url: base.to_owned(),
            ..Page::default()
        });
        if !title.trim().is_empty() {
            page.title = title.trim().to_owned();
        }
        if page
            .quotes
            .iter()
            .any(|q| q.text == quote.text && q.prefix == quote.prefix)
        {
            return false;
        }
        page.quotes.push(quote);
        true
    }

    pub fn remove(&mut self, key: &str, ids: &[String]) -> bool {
        let Some(page) = self.pages.get_mut(key) else {
            return false;
        };
        let before = page.quotes.len();
        page.quotes.retain(|q| !ids.contains(&q.id));
        let changed = page.quotes.len() != before;
        if page.quotes.is_empty() {
            self.pages.remove(key);
        }
        changed
    }

    pub fn holds(&self, key: &str, text: &str) -> bool {
        let solid = |text: &str| text.split_whitespace().collect::<String>();
        let inside = |part: &str, whole: &str| {
            part.chars().count() >= LEAST_PART_CHARACTERS && whole.contains(part)
        };
        let text = solid(text);
        self.pages.get(key).is_some_and(|page| {
            page.quotes
                .iter()
                .map(|quote| solid(&quote.text))
                .any(|quote| quote == text || inside(&text, &quote) || inside(&quote, &text))
        })
    }

    pub fn has_any(&self, profile: &str) -> bool {
        self.pages.values().any(|page| page.profile == profile)
    }

    pub fn search(&self, profile: &str, query: &str) -> Vec<ProviderRow> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut found: Vec<(bool, i64, &Page, &Quote)> = Vec::new();
        for page in self.pages.values().filter(|page| page.profile == profile) {
            let title = page.title.to_lowercase();
            for quote in &page.quotes {
                let text = quote.text.to_lowercase();
                let everywhere = words
                    .iter()
                    .all(|word| text.contains(word.as_str()) || title.contains(word.as_str()));
                if !everywhere {
                    continue;
                }
                let in_quote = words.iter().all(|word| text.contains(word.as_str()));
                found.push((in_quote, quote.at_ms, page, quote));
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        found
            .into_iter()
            .take(MOST_ROWS)
            .map(|(_, _, page, quote)| ProviderRow {
                title: format!(
                    "\u{201c}{}\u{201d}",
                    clipped(quote.text.trim(), ROW_CHARACTERS)
                ),
                url: fragment_url(&page.url, &quote.text),
                subtitle: (!page.title.is_empty()).then(|| page.title.clone()),
                icon: None,
            })
            .collect()
    }

    fn saved(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(&Saved {
            version: 1,
            pages: self.pages.values().cloned().collect(),
        })
        .ok()
    }
}

impl Shelf {
    fn load(&self, dir: Option<&PathBuf>) {
        if self.book.lock().loaded {
            return;
        }
        let pages = dir
            .and_then(|dir| DataDir::new(dir).read(FILE, MOST_FILE_BYTES).ok().flatten())
            .and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok())
            .map(|saved| saved.pages)
            .unwrap_or_default();
        let mut book = self.book.lock();
        if !book.loaded {
            book.fill(pages);
        }
    }

    pub fn with<R>(&self, read: impl FnOnce(&Book) -> R) -> R {
        read(&self.book.lock())
    }

    fn loaded(&self) -> bool {
        self.book.lock().loaded
    }

    fn change(self: &Arc<Self>, dir: Option<PathBuf>, edit: impl FnOnce(&mut Book) -> bool) {
        let bytes = {
            let mut book = self.book.lock();
            if !edit(&mut book) {
                return;
            }
            book.saved()
        };
        let (Some(dir), Some(bytes)) = (dir, bytes) else {
            return;
        };
        *self.unsaved.lock() = Some(bytes);
        let shelf = Arc::clone(self);
        let spawned =
            crate::counted::thread_under("ardia-highlights", crate::counted::token(), move || {
                let _writing = shelf.disk.lock();
                if let Some(bytes) = shelf.unsaved.lock().take()
                    && let Err(problem) = DataDir::new(&dir).write_atomic(FILE, &bytes)
                {
                    log::warn!("highlights couldn't be saved: {problem}");
                }
            });
        if let Err(problem) = spawned {
            log::warn!("highlights couldn't be saved: {problem}");
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct Answer {
    #[serde(default)]
    status: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    found: usize,
    #[serde(default)]
    ids: Vec<String>,
    quote: Option<Quote>,
}

fn answer_of(value: &Value) -> Option<Answer> {
    serde_json::from_str(value.as_str()?).ok()
}

fn script_call(quotes: &[Quote], mode: &str) -> String {
    let quotes = serde_json::to_string(quotes).unwrap_or_else(|_| "[]".to_owned());
    let mode = serde_json::to_string(mode).unwrap_or_else(|_| "\"apply\"".to_owned());
    format!("({SCRIPT})({quotes}, {mode})")
}

fn usable(quote: Quote) -> Option<Quote> {
    let text = quote.text.trim();
    if text.is_empty() || text.chars().count() > MOST_QUOTE_CHARACTERS {
        return None;
    }
    Some(Quote {
        text: text.to_owned(),
        prefix: clipped_tail(&quote.prefix, MOST_AROUND_CHARACTERS),
        suffix: quote.suffix.chars().take(MOST_AROUND_CHARACTERS).collect(),
        ..quote
    })
}

fn clipped_tail(text: &str, most: usize) -> String {
    let count = text.chars().count();
    text.chars().skip(count.saturating_sub(most)).collect()
}

impl AppCoordinator {
    fn highlight_shelf(&self) -> Arc<Shelf> {
        Arc::clone(&self.bridge.lock().highlights)
    }

    pub(crate) fn preload_highlights(&self) {
        let shelf = self.highlight_shelf();
        let dir = self.config.data_dir.clone();
        let spawned =
            crate::counted::thread_under("ardia-highlights", crate::counted::token(), move || {
                shelf.load(dir.as_ref());
            });
        if let Err(problem) = spawned {
            log::warn!("highlights couldn't be read: {problem}");
        }
    }

    fn highlight_page_key(&self, tab: &TabId) -> Option<String> {
        let state = self.store.snapshot();
        let listed = state.tab(tab.as_str())?;
        if listed.is_incognito() {
            return None;
        }
        page_key(listed.profile_id.as_str(), &listed.url)
    }

    pub(crate) fn restore_highlights(&self, tab: &TabId) {
        let shelf = self.highlight_shelf();
        if !shelf.loaded() {
            return;
        }
        let Some(key) = self.highlight_page_key(tab) else {
            return;
        };
        let quotes = shelf.with(|book| book.quotes(&key));
        if quotes.is_empty() {
            return;
        }
        let me = self.weak();
        let tab = tab.clone();
        self.spawn(async move {
            let call = script_call(&quotes, "apply");
            for attempt in 0..2 {
                if attempt > 0 {
                    let Some(clock) = me.upgrade().map(|me| me.clock()) else {
                        return;
                    };
                    let _ = clock.sleep("highlights-late-content", LATE_CONTENT).await;
                }
                let Some(answer) = run_on_page(&me, &tab, &call).await else {
                    return;
                };
                if answer.found >= quotes.len() || answer.status != "applied" {
                    break;
                }
            }
            ardia_telemetry::counts::count("highlights_restored");
        });
    }

    pub(crate) fn selection_highlighted_in(&self, tab: &TabId, text: &str) -> Option<bool> {
        let key = self.highlight_page_key(tab)?;
        Some(self.highlight_shelf().with(|book| book.holds(&key, text)))
    }

    pub(crate) fn highlight_selection_of(
        &self,
        tab: &TabId,
    ) -> oneshot::Receiver<HighlightOutcome> {
        let (reply, outcome) = oneshot::channel();
        let state = self.store.snapshot();
        let Some(listed) = state.tab(tab.as_str()) else {
            let _ = reply.send(HighlightOutcome::Failed);
            return outcome;
        };
        if listed.is_incognito() {
            let _ = reply.send(HighlightOutcome::Private);
            return outcome;
        }
        let profile = listed.profile_id.as_str().to_owned();
        let Some(key) = page_key(&profile, &listed.url) else {
            let _ = reply.send(HighlightOutcome::Failed);
            return outcome;
        };
        let shelf = self.highlight_shelf();
        if !shelf.loaded() {
            shelf.load(self.config.data_dir.as_ref());
        }
        let quotes = shelf.with(|book| book.quotes(&key));
        let dir = self.config.data_dir.clone();
        let me = self.weak();
        let tab = tab.clone();
        self.spawn(async move {
            let answer = run_on_page(&me, &tab, &script_call(&quotes, "toggle")).await;
            let result = match answer {
                Some(Answer {
                    status,
                    quote: Some(quote),
                    url,
                    title,
                    ..
                }) if status == "added" => match usable(quote) {
                    Some(quote) => {
                        let quote = Quote {
                            id: uuid::Uuid::new_v4().simple().to_string(),
                            at_ms: now_ms(),
                            ..quote
                        };
                        shelf.change(dir, |book| book.add(&profile, &url, &title, quote));
                        HighlightOutcome::Added
                    }
                    None => HighlightOutcome::TooLong,
                },
                Some(Answer {
                    status, url, ids, ..
                }) if status == "removed" => {
                    let key = page_key(&profile, &url).unwrap_or(key);
                    shelf.change(dir, |book| book.remove(&key, &ids));
                    HighlightOutcome::Removed
                }
                Some(Answer { status, .. }) if status == "empty" => HighlightOutcome::NoSelection,
                Some(Answer { status, .. }) if status == "long" => HighlightOutcome::TooLong,
                _ => HighlightOutcome::Failed,
            };
            ardia_telemetry::counts::count(match result {
                HighlightOutcome::Added => "highlights_added",
                HighlightOutcome::Removed => "highlights_removed",
                _ => "highlights_not_made",
            });
            let _ = reply.send(result);
        });
        outcome
    }

    pub(crate) fn page_highlights_of(&self, tab: &TabId) -> Option<String> {
        let key = self.highlight_page_key(tab)?;
        let shelf = self.highlight_shelf();
        if !shelf.loaded() {
            shelf.load(self.config.data_dir.as_ref());
        }
        shelf.with(|book| book.page(&key).map(markdown))
    }

    pub(crate) fn highlight_provider(&self) -> Option<PluginProvider> {
        let profile = self.store.snapshot().last_active_profile();
        let shelf = self.highlight_shelf();
        (shelf.loaded() && shelf.with(|book| book.has_any(profile.as_str()))).then(|| {
            PluginProvider {
                id: PROVIDER_ID.to_owned(),
                title: PROVIDER_TITLE.to_owned(),
                keyword: Some(PROVIDER_KEYWORD.to_owned()),
                global: true,
            }
        })
    }

    pub(crate) fn highlight_rows(&self, query: &str) -> oneshot::Receiver<Vec<ProviderRow>> {
        let (reply, rows) = oneshot::channel();
        let profile = self.store.snapshot().last_active_profile();
        let found = self
            .highlight_shelf()
            .with(|book| book.search(profile.as_str(), query));
        let _ = reply.send(found);
        rows
    }
}

async fn run_on_page(
    me: &std::sync::Weak<AppCoordinator>,
    tab: &TabId,
    call: &str,
) -> Option<Answer> {
    let (engine, engine_tab, world) = {
        let coordinator = me.upgrade()?;
        let engine = coordinator.engine()?;
        let engine_tab = coordinator.engine_tab(tab)?;
        let world = coordinator.reader_world(engine_tab);
        (engine, engine_tab, world)
    };
    let (value, world) =
        crate::reader::evaluate_in_world(engine.as_ref(), engine_tab, world, call).await;
    me.upgrade()?.keep_reader_world(engine_tab, world);
    value.as_ref().and_then(answer_of)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quote(id: &str, text: &str, at_ms: i64) -> Quote {
        Quote {
            id: id.into(),
            text: text.into(),
            at_ms,
            ..Quote::default()
        }
    }

    #[test]
    fn pages_are_kept_per_profile_and_address_without_the_fragment() {
        assert_eq!(
            page_key("Default", "https://a.com/x?y=1#top"),
            Some("Default\u{1f}https://a.com/x?y=1".into())
        );
        assert_eq!(page_key("Default", "ardia://settings"), None);
        assert_eq!(page_key("Default", "file:///tmp/a.html"), None);
        let mut book = Book::default();
        assert!(book.add(
            "Default",
            "https://a.com/x#one",
            "A page",
            quote("1", "first", 1)
        ));
        assert!(book.add(
            "Default",
            "https://a.com/x#two",
            "",
            quote("2", "second", 2)
        ));
        assert!(!book.add("Default", "https://a.com/x", "", quote("3", "second", 3)));
        let key = page_key("Default", "https://a.com/x").unwrap();
        assert_eq!(book.quotes(&key).len(), 2);
        assert_eq!(book.page(&key).unwrap().title, "A page");
        assert!(book.has_any("Default"));
        assert!(!book.has_any("Work"));
        assert!(book.remove(&key, &["1".into(), "2".into()]));
        assert!(book.page(&key).is_none());
        assert!(!book.has_any("Default"));
    }

    #[test]
    fn a_link_to_a_highlight_scrolls_to_its_words() {
        assert_eq!(
            fragment_url(
                "https://a.com/p#old",
                "Passkeys use public-key cryptography, & more"
            ),
            "https://a.com/p#:~:text=Passkeys%20use%20public%2Dkey%20cryptography%2C%20%26%20more"
        );
        let long = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";
        assert_eq!(
            fragment_url("https://a.com/p", long),
            "https://a.com/p#:~:text=one%20two%20three%20four,thirteen%20fourteen%20fifteen%20sixteen"
        );
    }

    #[test]
    fn search_finds_quotes_by_their_words_and_page_title_newest_first() {
        let mut book = Book::default();
        book.add(
            "Default",
            "https://a.com/1",
            "Rust Book",
            quote("1", "Ownership moves values", 10),
        );
        book.add(
            "Default",
            "https://a.com/2",
            "Notes",
            quote("2", "Borrowing lends ownership", 20),
        );
        book.add(
            "Work",
            "https://a.com/3",
            "Work",
            quote("3", "ownership of the roadmap", 30),
        );
        let rows = book.search("Default", "ownership");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].title, "\u{201c}Borrowing lends ownership\u{201d}");
        assert_eq!(rows[0].subtitle.as_deref(), Some("Notes"));
        assert!(rows[0].url.starts_with("https://a.com/2#:~:text="));
        let by_title = book.search("Default", "rust moves");
        assert_eq!(by_title.len(), 1);
        assert_eq!(book.search("Default", "").len(), 2);
        assert!(book.search("Default", "roadmap").is_empty());
    }

    #[test]
    fn copied_highlights_read_as_markdown_quotes_under_the_page() {
        let page = Page {
            profile: "Default".into(),
            url: "https://a.com/p".into(),
            title: "A Page".into(),
            quotes: vec![
                quote("1", "First line.", 1),
                quote("2", " Second line. ", 2),
            ],
        };
        assert_eq!(
            markdown(&page),
            "# A Page\n\nSource: https://a.com/p\n\n> First line.\n\n> Second line.\n"
        );
    }

    #[test]
    fn a_new_highlight_is_read_from_the_page_before_it_has_an_id() {
        let said = serde_json::json!(
            r#"{"url":"https://a.com/x","title":"A","status":"added","quote":{"text":"Bats","prefix":"","suffix":" are"}}"#
        );
        let answer = answer_of(&said).expect("the page's answer");
        assert_eq!(answer.status, "added");
        assert_eq!(usable(answer.quote.unwrap()).unwrap().text, "Bats");
    }

    #[test]
    fn a_quote_from_the_page_is_trimmed_and_its_context_clipped() {
        let raw = Quote {
            text: "  kept  ".into(),
            prefix: "p".repeat(100),
            suffix: "s".repeat(100),
            ..Quote::default()
        };
        let kept = usable(raw).unwrap();
        assert_eq!(kept.text, "kept");
        assert_eq!(kept.prefix.chars().count(), MOST_AROUND_CHARACTERS);
        assert_eq!(kept.suffix.chars().count(), MOST_AROUND_CHARACTERS);
        assert!(usable(quote("1", "   ", 0)).is_none());
        assert!(usable(quote("1", &"x".repeat(MOST_QUOTE_CHARACTERS + 1), 0)).is_none());
    }

    #[test]
    fn a_selection_is_known_as_a_highlight_when_it_is_one_or_a_real_part_of_one() {
        let url = "https://a.example/page";
        let key = page_key("main", url).unwrap();
        let mut book = Book::default();
        let quote = Quote {
            text: "Wrens are a family of small brown birds".into(),
            ..Quote::default()
        };
        assert!(book.add("main", url, "Wren", quote));
        assert!(book.holds(&key, " Wrens are a\nfamily of small brown  birds"));
        assert!(book.holds(&key, "family of small brown"));
        assert!(book.holds(&key, "Wrens are a family of small brown birds. They sing"));
        assert!(!book.holds(&key, "small"));
        assert!(!book.holds("other", "family of small brown"));
    }

    #[test]
    fn saved_highlights_load_back_into_the_book() {
        let mut book = Book::default();
        book.add("Default", "https://a.com/1", "One", quote("1", "kept", 1));
        let bytes = book.saved().unwrap();
        let saved: Saved = serde_json::from_slice(&bytes).unwrap();
        let mut again = Book::default();
        again.fill(saved.pages);
        assert!(again.loaded);
        assert_eq!(
            again.quotes(&page_key("Default", "https://a.com/1").unwrap()),
            vec![quote("1", "kept", 1)]
        );
    }
}
