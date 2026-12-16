use ardia_state::ProfileId;
use ardia_theme::layout::sidebar;
use gpui::{
    AnyElement, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, prelude::*,
};

use crate::icon_picker::symbols::{SymbolWeight, icon_symbol, symbol};
use crate::primitives::icons::{Icon, icon};
use crate::scale::px;
use crate::window::chrome::Chrome;

pub const TOP: f32 = 2.0;
pub const LABEL_SIZE: f32 = 13.0;
pub const ICON_SIZE: f32 = 13.0;
pub const LIGHT_INK: f32 = 0.57;

pub fn shown(c: &Chrome) -> bool {
    c.layout.sidebar_field
        && ardia_theme::theme_look::shows("spaceName")
        && !c.state.minimalism_in(c.window.id.as_str())
}

pub fn space_row(c: &Chrome, profile: &ProfileId) -> Option<AnyElement> {
    if !shown(c) {
        return None;
    }
    let space = c.state.profiles.get(profile)?;
    let ink = if c.p.dark {
        c.p.text_secondary
    } else {
        gpui::black().opacity(LIGHT_INK)
    };
    let chosen = space.icon.as_deref();
    let mark = match (icon_symbol(chosen), chosen) {
        (Some(name), _) => symbol(
            c.host.as_ref(),
            name,
            ICON_SIZE,
            sidebar::ROW_FAVICON,
            SymbolWeight::Semibold,
            ink,
        ),
        (None, Some(text)) => div()
            .text_size(px(ICON_SIZE))
            .child(SharedString::from(text.to_owned()))
            .into_any_element(),
        (None, None) => icon(Icon::Planet, sidebar::ROW_FAVICON, ink).into_any_element(),
    };
    Some(
        div()
            .debug_selector(|| "space-row".into())
            .flex_none()
            .mt(px(TOP))
            .mb(px(sidebar::row_gap()))
            .h(px(sidebar::row_height()))
            .pl(px(sidebar::ROW_CONTENT_LEFT))
            .pr(px(sidebar::ROW_TRAILING))
            .flex()
            .items_center()
            .gap(px(crate::sidebar::tab_row::TITLE_GAP))
            .child(
                div()
                    .flex_none()
                    .size(px(sidebar::ROW_FAVICON))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(mark),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(c.points(LABEL_SIZE)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child(SharedString::from(space.name.clone())),
            )
            .into_any_element(),
    )
}
