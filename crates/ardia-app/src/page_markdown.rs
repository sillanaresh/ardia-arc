use ardia_state::TabId;
use futures::channel::oneshot;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::control_ops::kit::now;
use crate::control_ops::table::{Done, SocketMethod, method};
use crate::control_ops::targets::tab_of;
use crate::coordinator::AppCoordinator;

pub const MARKDOWN: &str = include_str!("../assets/reader/markdown.js");
pub const MOST_CHARACTERS: usize = 1_000_000;

#[derive(Debug, Default, Deserialize, PartialEq)]
pub struct PageMarkdown {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub markdown: String,
}

pub fn markdown_call() -> String {
    format!(
        "(() => JSON.stringify(({MARKDOWN})({})))()",
        crate::reader::READABILITY
    )
}

pub fn document_of(value: &Value) -> Option<String> {
    let page: PageMarkdown = serde_json::from_str(value.as_str()?).ok()?;
    document(&page)
}

pub fn document(page: &PageMarkdown) -> Option<String> {
    let body = page.markdown.trim();
    if body.is_empty() {
        return None;
    }
    let title = page.title.trim();
    let heading = format!("# {title}");
    let mut out = String::new();
    if !title.is_empty() && body.lines().next() != Some(heading.as_str()) {
        out.push_str(&heading);
        out.push_str("\n\n");
    }
    if !page.url.trim().is_empty() {
        out.push_str("Source: ");
        out.push_str(page.url.trim());
        out.push_str("\n\n");
    }
    out.push_str(body);
    out.push('\n');
    Some(within_limit(out))
}

fn within_limit(mut text: String) -> String {
    if let Some((cut, _)) = text.char_indices().nth(MOST_CHARACTERS) {
        text.truncate(cut);
        text.push('\n');
    }
    text
}

fn markdown(c: &AppCoordinator, _: u64, params: Value, done: Done) {
    let tab = match tab_of(&now(c), params.get("tab")) {
        Ok(tab) => tab,
        Err(problem) => return done(Err(problem)),
    };
    let reply = c.page_markdown_of(&tab);
    c.spawn(async move {
        done(Ok(json!({ "markdown": reply.await.ok().flatten() })));
    });
}

pub const METHODS: &[SocketMethod] = &[method! {
    "tabs.markdown", false, Later(markdown), "{markdown}",
    "Read a tab's page as clean Markdown: its title, its address, then its main text. markdown is null when the page is asleep or has no text",
    json!({ "type": "object", "properties": {
        "tab": { "type": "string", "description": "A tab id from windows or tabs.list" }
    }, "required": ["tab"], "additionalProperties": false })
}];

impl AppCoordinator {
    pub(crate) fn page_markdown_of(&self, tab: &TabId) -> oneshot::Receiver<Option<String>> {
        let (answer, reply) = oneshot::channel();
        let readable = self
            .store
            .snapshot()
            .tab(tab.as_str())
            .is_some_and(|listed| crate::reader::readable(&listed.url));
        let (Some(engine), Some(engine_tab), true) =
            (self.engine(), self.engine_tab(tab), readable)
        else {
            let _ = answer.send(None);
            return reply;
        };
        let world = self.reader_world(engine_tab);
        let me = self.weak();
        self.spawn(async move {
            let (value, world) = crate::reader::evaluate_in_world(
                engine.as_ref(),
                engine_tab,
                world,
                &markdown_call(),
            )
            .await;
            if let Some(me) = me.upgrade() {
                me.keep_reader_world(engine_tab, world);
            }
            let text = value.as_ref().and_then(document_of);
            ardia_telemetry::counts::count(if text.is_some() {
                "page_markdown_copies"
            } else {
                "page_markdown_failures"
            });
            let _ = answer.send(text);
        });
        reply
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(title: &str, url: &str, markdown: &str) -> PageMarkdown {
        PageMarkdown {
            title: title.into(),
            url: url.into(),
            markdown: markdown.into(),
        }
    }

    #[test]
    fn a_page_copies_as_its_title_its_address_then_the_article() {
        assert_eq!(
            document(&page(
                "Learn Inference",
                "https://learn-inference.com/",
                "\nBatching keeps the GPU busy.\n"
            ))
            .as_deref(),
            Some(
                "# Learn Inference\n\nSource: https://learn-inference.com/\n\nBatching keeps the GPU busy.\n"
            )
        );
    }

    #[test]
    fn an_article_that_starts_with_its_title_isnt_given_it_twice() {
        let text = document(&page("Notes", "https://a.example/", "# Notes\n\nBody")).unwrap();
        assert_eq!(text, "Source: https://a.example/\n\n# Notes\n\nBody\n");
    }

    #[test]
    fn an_empty_page_copies_nothing_and_a_bad_answer_is_ignored() {
        assert_eq!(document(&page("Title", "https://a.example/", "  \n")), None);
        assert_eq!(document_of(&Value::Null), None);
        assert_eq!(document_of(&Value::String("not json".into())), None);
        let answer = serde_json::json!({"title": "T", "url": "", "markdown": "Hi"}).to_string();
        assert_eq!(
            document_of(&Value::String(answer)).as_deref(),
            Some("# T\n\nHi\n")
        );
    }

    #[test]
    fn a_huge_page_is_cut_on_a_character_boundary() {
        let body = "é".repeat(MOST_CHARACTERS + 10);
        let text = document(&page("", "", &body)).unwrap();
        assert_eq!(text.chars().count(), MOST_CHARACTERS + 1);
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn the_call_hands_readability_to_the_converter_and_posts_text() {
        let call = markdown_call();
        assert!(call.starts_with("(() => JSON.stringify(("));
        assert!(call.contains(crate::reader::READABILITY));
    }
}
