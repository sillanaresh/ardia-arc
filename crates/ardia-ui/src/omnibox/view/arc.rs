use super::*;
use crate::icon_picker::symbols::SymbolWeight;
use crate::omnibox::frame::{WINDOW_MARGIN, centred_bar_left};

pub const PART: &str = "arcCommandBar";
pub const WIDTH: f32 = 766.0;
pub const RADIUS: f32 = 14.0;
pub const ABOVE_CENTRE: f32 = 5.0;
pub const START_ROWS: usize = 5;
pub const FIELD_ROW: f32 = 63.5;
pub const FIELD_FONT: f32 = 18.0;
pub const ICON_LEFT: f32 = 23.0;
pub const FIELD_GAP: f32 = 12.0;
pub const SEARCH_GLYPH: f32 = 12.5;
pub const SEARCH_LIFT: f32 = 1.0;
pub const FIELD_LIFT: f32 = -1.0;
pub const PLACEHOLDER: &str = "Search or Enter URL...";
pub const PLACEHOLDER_INK: f32 = 0.57;
pub const CARET: u32 = 0x0270fb;
pub const DIVIDER: f32 = 0.5;
pub const DIVIDER_INSET: f32 = 11.5;
pub const DIVIDER_INK: f32 = 0.116;
pub const LIST_X: f32 = 9.5;
pub const LIST_TOP: f32 = 4.0;
pub const LIST_BELOW: f32 = 9.5;
pub const ROW_HEIGHT: f32 = 46.0;
pub const ROW_GAP_Y: f32 = 2.0;
pub const ROW_PITCH: f32 = ROW_HEIGHT + 2.0 * ROW_GAP_Y;
pub const ROW_RADIUS: f32 = 5.5;
pub const ROW_PAD_LEFT: f32 = 10.0;
pub const ROW_PAD_RIGHT: f32 = 13.0;
pub const TILE: f32 = 24.0;
pub const TILE_RADIUS: f32 = 4.0;
pub const TITLE_GAP: f32 = 8.0;
pub const TITLE_FONT: f32 = 13.0;
pub const TITLE_INK: f32 = 0.84;
pub const HINT_INK: f32 = 0.39;
pub const HINT_GAP: f32 = 8.5;
pub const ARROW_BOX: f32 = 24.0;
pub const ARROW_RADIUS: f32 = 4.0;
pub const ARROW_GLYPH: f32 = 14.0;
pub const ARROW_FILL: f32 = 0.056;
pub const ARROW_INK: f32 = 0.555;
pub const HIGHLIGHT_SATURATION: f32 = 0.478;
pub const SURFACE_LIGHTNESS: f32 = 250.0 / 255.0;
pub const BORDER_INK: f32 = 0.38;
pub const SHADOW_INK: f32 = 0.55;
pub const SHADOW_Y: f32 = 24.0;
pub const SHADOW_BLUR: f32 = 48.0;

pub fn on() -> bool {
    ardia_theme::theme_look::shows(PART)
}

pub fn shown(variant: Variant) -> bool {
    matches!(variant, Variant::Floating | Variant::Dropdown) && on()
}

pub fn centred(variant: Variant) -> bool {
    variant == Variant::Floating && on()
}

pub fn frame(c: &Chrome) -> Frame {
    let card = c.layout.card;
    let width = WIDTH.min(card.w - 2.0 * WINDOW_MARGIN).max(0.0);
    let left = centred_bar_left(card, width, c.layout.width);
    let tallest = panel_height(c, Variant::Floating, list_height(c, START_ROWS));
    let top = ((c.layout.height - tallest) / 2.0 - ABOVE_CENTRE)
        .round()
        .max(card.y + WINDOW_MARGIN);
    Frame { left, top, width }
}

pub fn list_height(c: &Chrome, rows: usize) -> f32 {
    if rows == 0 {
        0.0
    } else {
        rows as f32 * snap(c, ROW_PITCH)
            + snap(c, DIVIDER)
            + snap(c, LIST_TOP)
            + snap(c, LIST_BELOW)
    }
}

pub fn field_style(look: &Look, mut style: InputStyle) -> InputStyle {
    style.font_size = FIELD_FONT;
    if !look.dark {
        style.placeholder = gpui::black().opacity(PLACEHOLDER_INK);
        style.caret = gpui::rgb(CARET).into();
    }
    style
}

pub fn placeholder() -> String {
    crate::i18n::t(PLACEHOLDER).to_owned()
}

pub fn search_glyph(c: &Chrome) -> AnyElement {
    let ink = if c.p.dark { c.p.text } else { gpui::black() };
    div()
        .mb(px(SEARCH_LIFT))
        .child(icon(Icon::Search, SEARCH_GLYPH, ink).weight(SymbolWeight::Semibold))
        .into_any_element()
}

pub fn surface(c: &Chrome, radius: f32) -> gpui::Div {
    let black = gpui::black();
    let (fill, border) = if c.p.dark {
        (c.p.ntp_bar, c.p.ntp_bar_border)
    } else {
        (
            gpui::hsla(0.0, 0.0, SURFACE_LIGHTNESS, 1.0),
            black.opacity(BORDER_INK),
        )
    };
    div()
        .rounded(px(radius))
        .bg(fill)
        .border(px(HAIRLINE))
        .border_color(border)
        .shadow(vec![shadow(
            black.opacity(SHADOW_INK),
            SHADOW_Y,
            SHADOW_BLUR,
        )])
}

pub fn divider(c: &Chrome) -> AnyElement {
    let ink = if c.p.dark {
        c.p.divider
    } else {
        gpui::black().opacity(DIVIDER_INK)
    };
    div()
        .flex_none()
        .h(px(DIVIDER))
        .mx(px(DIVIDER_INSET))
        .bg(ink)
        .into_any_element()
}

fn highlight(c: &Chrome) -> Hsla {
    if c.p.dark {
        return selected_fill(c);
    }
    crate::sidebar::group_list::folder_icon::arc_space_tint(
        &c.look.theme.window_tint,
        HIGHLIGHT_SATURATION,
    )
    .map(hsla)
    .unwrap_or_else(|| selected_fill(c))
}

struct Inks {
    title: Hsla,
    hint: Hsla,
    arrow_fill: Hsla,
    arrow: Hsla,
}

fn inks(c: &Chrome, selected: bool) -> Inks {
    let black = gpui::black();
    let white = gpui::white();
    match (selected, c.p.dark) {
        (true, _) => Inks {
            title: white,
            hint: white,
            arrow_fill: white,
            arrow: highlight(c),
        },
        (false, false) => Inks {
            title: black.opacity(TITLE_INK),
            hint: black.opacity(HINT_INK),
            arrow_fill: black.opacity(ARROW_FILL),
            arrow: black.opacity(ARROW_INK),
        },
        (false, true) => Inks {
            title: c.p.text,
            hint: c.p.text_tertiary,
            arrow_fill: c.p.command_hover,
            arrow: c.p.text_secondary,
        },
    }
}

fn tile(c: &Chrome, s: &Suggestion, selected: bool, ink: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(TILE))
        .rounded(px(TILE_RADIUS))
        .flex()
        .items_center()
        .justify_center()
        .when(selected, |this| this.bg(gpui::white()))
        .child(suggestion_icon(c, s, ink))
        .into_any_element()
}

fn arrow_box(ink: &Inks) -> AnyElement {
    div()
        .flex_none()
        .ml(px(HINT_GAP))
        .size(px(ARROW_BOX))
        .rounded(px(ARROW_RADIUS))
        .bg(ink.arrow_fill)
        .flex()
        .items_center()
        .justify_center()
        .child(icon(Icon::ArrowRight, ARROW_GLYPH, ink.arrow).weight(SymbolWeight::Medium))
        .into_any_element()
}

fn title(s: &Suggestion, switches: bool, ink: &Inks) -> AnyElement {
    let (title, accessory) = suggestion_labels(s);
    let accessory = accessory.filter(|_| !switches);
    div()
        .ml(px(TITLE_GAP))
        .flex_shrink(1.)
        .min_w_0()
        .overflow_hidden()
        .flex()
        .items_center()
        .whitespace_nowrap()
        .text_size(px(TITLE_FONT))
        .font_weight(FontWeight::SEMIBOLD)
        .child(
            div()
                .flex_shrink(0.)
                .max_w_full()
                .truncate()
                .text_color(ink.title)
                .child(SharedString::from(title)),
        )
        .when_some(accessory, |this, accessory| {
            this.child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink.hint)
                    .child(SharedString::from(format!(" — {accessory}"))),
            )
        })
        .into_any_element()
}

fn hint(label: String, index: usize, ink: &Inks) -> AnyElement {
    div()
        .debug_selector(move || format!("suggestion-hint-{index}"))
        .flex_shrink(1.0)
        .min_w_0()
        .ml(px(HINT_GAP))
        .truncate()
        .text_size(px(TITLE_FONT))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink.hint)
        .child(SharedString::from(label))
        .into_any_element()
}

pub fn row(
    c: &Chrome,
    index: usize,
    s: &Suggestion,
    selected: bool,
    trailing: Option<String>,
    live: bool,
) -> AnyElement {
    let switches = matches!(
        s,
        Suggestion::Page {
            tab_id: Some(_),
            ..
        }
    );
    let ink = inks(c, selected);
    let label = if switches {
        Some(crate::i18n::t("Switch to Tab").to_owned())
    } else {
        trailing
            .or_else(|| row_hint(s))
            .map(|hint| hint.trim_end_matches('\u{21e5}').trim_end().to_owned())
    };
    let spoken = match (suggestion_labels(s), &label) {
        ((title, _), Some(label)) if switches => format!("{title} \u{2014} {label}"),
        ((title, Some(accessory)), Some(label)) => {
            format!("{title} \u{2014} {accessory} \u{2014} {label}")
        }
        ((title, Some(accessory)), None) => format!("{title} \u{2014} {accessory}"),
        ((title, None), Some(label)) => format!("{title} \u{2014} {label}"),
        ((title, None), None) => title,
    };
    let group = SharedString::from(format!("suggestion-row-{index}"));
    let hover_fill = c.p.command_hover;
    let pick = c.emit.clone();
    let removable = live && removable_url(Some(s)).is_some();
    let icon_ink = if selected {
        highlight(c)
    } else {
        c.p.text_secondary
    };
    div()
        .id(("suggestion", index))
        .a11y(Role::ListBoxOption, spoken)
        .aria_selected(selected)
        .debug_selector(move || format!("suggestion-{index}"))
        .group(group.clone())
        .h(px(ROW_HEIGHT))
        .my(px(ROW_GAP_Y))
        .rounded(px(ROW_RADIUS))
        .pl(px(ROW_PAD_LEFT))
        .pr(px(ROW_PAD_RIGHT))
        .flex()
        .items_center()
        .when(selected, |this| this.bg(highlight(c)))
        .when(!selected, |this| {
            this.hover(move |style| style.bg(hover_fill))
        })
        .when(live, |this| {
            this.on_click(move |_, window, cx| {
                pick.send(Msg::Panel(PanelMsg::Pick(index)), window, cx)
            })
        })
        .child(tile(c, s, selected, icon_ink))
        .child(title(s, switches, &ink))
        .child(div().flex_1())
        .when_some(label, |this, label| this.child(hint(label, index, &ink)))
        .when(switches, |this| this.child(arrow_box(&ink)))
        .when(removable, |this| {
            this.child(remove_button(c, index, group, selected))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_rows_make_arcs_329_point_panel() {
        let field = 2.0 * HAIRLINE + FIELD_ROW;
        let list = DIVIDER + LIST_TOP + 5.0 * ROW_PITCH + LIST_BELOW;
        assert_eq!(ROW_PITCH, 50.0);
        assert_eq!(field + list, 328.5);
        assert_eq!(
            ICON_LEFT + HAIRLINE + ICON_SLOT / 2.0,
            32.5,
            "the magnifier sits over the row icons"
        );
        assert_eq!(
            HAIRLINE + LIST_X + ROW_PAD_LEFT + TILE / 2.0,
            32.0,
            "row icons sit in Arc's column"
        );
    }
}
