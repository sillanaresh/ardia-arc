use std::cell::RefCell;
use std::rc::Rc;

use ardia_state::omnibox::url::{display_host, host_of};
use ardia_state::tabs::Tab;
use ardia_theme::layout::panel;
use ardia_theme::tokens::{popover_width, radius, space};
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, prelude::*};

use crate::msg::Msg;
use crate::primitives::favicon::render_favicon;
use crate::qr_code::{QUIET_ZONE, QrCode, encode};
use crate::scale::px;
use crate::site::controls::PanelPlace;
use crate::site::parts::{PanelRow, emit_click, panel_header, panel_separator};
use crate::window::chrome::Chrome;

pub const WIDTH: f32 = popover_width::S;
pub const CODE_SIDE: f32 = 184.0;
pub const SUBTITLE: &str = "Scan with your phone's camera";
pub const UNAVAILABLE: &str = "This address is too long for a QR code";

thread_local! {
    static LAST: RefCell<Option<(String, Option<Rc<QrCode>>)>> = const { RefCell::new(None) };
}

pub fn shareable(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

pub fn code_for(url: &str) -> Option<Rc<QrCode>> {
    LAST.with_borrow_mut(|last| {
        if let Some((cached, code)) = last.as_ref()
            && cached == url
        {
            return code.clone();
        }
        let code = encode(url).map(Rc::new);
        *last = Some((url.to_owned(), code.clone()));
        code
    })
}

pub fn module_points(size: usize) -> f32 {
    ((CODE_SIDE / size as f32) * 2.0).floor().max(1.0) / 2.0
}

fn code_card(code: &QrCode) -> AnyElement {
    let module = module_points(code.size);
    let side = module * code.size as f32;
    let quiet = module * QUIET_ZONE as f32;
    let runs = code.dark_runs();
    let squares = gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            for (x, y, len) in runs {
                let corner = gpui::point(px(x as f32 * module), px(y as f32 * module));
                let size = gpui::size(px(len as f32 * module), px(module));
                window.paint_quad(gpui::fill(
                    gpui::Bounds::new(bounds.origin + corner, size),
                    gpui::black(),
                ));
            }
        },
    );
    div()
        .debug_selector(|| "qr-code".into())
        .flex_none()
        .p(px(quiet))
        .rounded(px(radius::control()))
        .bg(gpui::white())
        .child(squares.size(px(side)))
        .into_any_element()
}

pub fn qr_code_panel(c: &Chrome, tab: &Tab, place: PanelPlace) -> AnyElement {
    let p = c.p;
    let host = display_host(&host_of(&tab.url));
    let code = shareable(&tab.url).then(|| code_for(&tab.url)).flatten();
    let body = match code.as_deref() {
        Some(code) => code_card(code),
        None => div()
            .px(px(panel::INSET))
            .text_color(p.text_secondary)
            .child(UNAVAILABLE)
            .into_any_element(),
    };
    let panel = p
        .popover_panel("site-qr-code", radius::card())
        .debug_selector(|| "site-qr-code".into())
        .w(px(WIDTH))
        .flex()
        .flex_col()
        .pt(px(panel::INSET))
        .pb(px(panel::ROW_INSET))
        .text_color(p.text)
        .child(panel_header(
            c,
            render_favicon(&c.favicon(tab), panel::ICON_SLOT, p),
            if host.is_empty() {
                "This Page".to_owned()
            } else {
                host
            },
            Some(SUBTITLE.into()),
        ))
        .child(
            div()
                .flex()
                .justify_center()
                .pt(px(space::S))
                .pb(px(space::M))
                .child(body),
        )
        .child(panel_separator(c))
        .child(
            PanelRow::new("qr-copy-link", "Copy Link")
                .icon("link")
                .on_click(emit_click(
                    c,
                    vec![Msg::CloseOverlays, Msg::command("copyUrl")],
                ))
                .render(c),
        );
    div()
        .absolute()
        .left(px(place.left))
        .top(px(place.top))
        .child(panel)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_land_on_whole_pixels_and_the_code_stays_inside_the_panel() {
        for url in [
            "https://ardia.dev/",
            "https://www.google.com/search?q=a+fairly+long+query+with+words",
            &format!("https://example.com/{}", "a".repeat(600)),
        ] {
            let code = code_for(url).expect("fits");
            let module = module_points(code.size);
            assert_eq!((module * 2.0).fract(), 0.0);
            assert!(
                module * code.size as f32 >= CODE_SIDE * 0.75,
                "{url}: {module}"
            );
            let card = module * (code.size + 2 * QUIET_ZONE) as f32;
            assert!(card <= WIDTH - 2.0 * space::L, "{url}: {card}");
        }
    }

    #[test]
    fn only_web_addresses_are_offered() {
        assert!(shareable("https://github.com/"));
        assert!(shareable("HTTP://example.com"));
        assert!(!shareable("ardia://settings"));
        assert!(!shareable("file:///Users/me/notes.txt"));
        assert!(!shareable(""));
    }

    #[test]
    fn the_same_address_reuses_its_code() {
        let first = code_for("https://ardia.dev/a").expect("fits");
        let again = code_for("https://ardia.dev/a").expect("fits");
        assert!(Rc::ptr_eq(&first, &again));
        let other = code_for("https://ardia.dev/b").expect("fits");
        assert!(!Rc::ptr_eq(&first, &other));
    }
}
