use std::rc::Rc;
use std::time::Duration;

use ardia_shell::{NativeWidget, WidgetContext, WidgetEmitter};
use ardia_theme::RgbaColor;
use ardia_theme::tokens::DARK;
use gpui::{
    AnyElement, App, ClipboardItem, Div, ElementId, Entity, Font, FontStyle, FontWeight, Hsla,
    InteractiveText, SharedString, StrikethroughStyle, StyledText, TextRun, UnderlineStyle, Window,
    div, prelude::*, px, relative,
};
use serde_json::json;

use super::{MAX_MARKDOWN_BYTES, clip, color, late_tooltip, styled};
use crate::plugins::markdown::code::Kind;
use crate::plugins::markdown::math::{self, Math};
use crate::plugins::markdown::{
    Align, Block, Callout, ListItem, Marker, Span, Table, parse_markdown,
};
use crate::primitives::controls::PushButton;
use crate::primitives::icons::{Icon, symbol_icon};
use crate::primitives::theme_bridge::hsla;
use crate::primitives::tokens::{THICK_HAIRLINE, type_size};

const LINE: f32 = 1.55;
const PARAGRAPH_GAP: f32 = 11.0;
const LIST_GAP: f32 = 5.0;
const MARKER: f32 = 16.0;
const COLUMN_GAP: f32 = 16.0;
const NARROWEST_COLUMN: f32 = 90.0;
const WIDEST_COLUMN: f32 = 420.0;
const CORNER: f32 = 10.0;
const READING: f32 = 0.86;
const COPIED: Duration = Duration::from_millis(1500);

pub struct MarkdownWidget;

#[derive(Default)]
struct Answer {
    source: String,
    blocks: Rc<Vec<Block>>,
    copied: Option<usize>,
}

pub(crate) fn markdown_heading_size(level: u8) -> f32 {
    match level {
        1 => type_size::large(),
        2 => type_size::title(),
        _ => type_size::body(),
    }
}

fn reading_size() -> f32 {
    type_size::body() + 1.0
}

impl NativeWidget for MarkdownWidget {
    fn props_type(&self) -> &str {
        "{ source: string }"
    }

    fn events(&self) -> &[(&'static str, &'static str)] {
        &[("link", "string")]
    }

    fn doc(&self) -> Option<&str> {
        Some(
            "Draws Markdown: nested lists, tables, coloured code with a copy button, callouts and formulas. A pressed link is handed to onLink; nothing is loaded from the web.",
        )
    }

    fn render(&self, cx: WidgetContext<'_>, window: &mut Window, app: &mut App) -> AnyElement {
        let source = clip(cx.prop_str("source").unwrap_or(""), MAX_MARKDOWN_BYTES);
        let state = window.use_keyed_state(cx.id.clone(), app, |_, _| Answer::default());
        if state.read(app).source != source {
            let source = source.to_owned();
            state.update(app, |answer, _| {
                answer.blocks = Rc::new(parse_markdown(&source));
                answer.source = source;
            });
        }
        let blocks = Rc::clone(&state.read(app).blocks);
        let ink = color(&cx, "ink", hsla(DARK.text_primary));
        let font = window.text_style().font();
        let mut page = Page {
            id: cx.id.clone(),
            next: 0,
            copied: state.read(app).copied,
            state,
            links: cx.emitter.listens("link").then(|| cx.emitter.clone()),
            mono: Font {
                family: crate::look::mono_font(),
                ..font.clone()
            },
            font,
            ink,
            dark: ink.l > 0.5,
            window,
        };
        let drawn = page.stack(&blocks, 0);
        styled(
            drawn.debug_selector(|| "shell-markdown".to_owned()),
            cx.style,
        )
        .into_any_element()
    }
}

struct Page<'a> {
    id: ElementId,
    next: usize,
    copied: Option<usize>,
    state: Entity<Answer>,
    links: Option<WidgetEmitter>,
    font: Font,
    mono: Font,
    ink: Hsla,
    dark: bool,
    window: &'a mut Window,
}

#[derive(Clone, Copy)]
struct Words {
    size: f32,
    weight: FontWeight,
    ink: Hsla,
}

impl Page<'_> {
    fn number(&mut self) -> usize {
        self.next += 1;
        self.next
    }

    fn id(&self, name: &'static str, number: usize) -> ElementId {
        ElementId::NamedChild(
            std::sync::Arc::new(self.id.clone()),
            SharedString::from(format!("{name}-{number}")),
        )
    }

    fn pick(&self, light: u32, dark: u32) -> Hsla {
        hsla(RgbaColor::hex(if self.dark { dark } else { light }))
    }

    fn quiet(&self) -> Hsla {
        self.ink.opacity(0.6)
    }

    fn line(&self) -> Hsla {
        self.ink.opacity(0.12)
    }

    fn reading(&self) -> Words {
        Words {
            size: reading_size(),
            weight: FontWeight::NORMAL,
            ink: self.ink.opacity(READING),
        }
    }

    fn runs(&self, spans: &[Span], look: Words) -> (String, Vec<TextRun>) {
        let link = self.pick(0x2F6DB5, 0x8DB8F0);
        let mut text = String::new();
        let mut runs = Vec::new();
        for span in spans.iter().filter(|span| !span.text.is_empty()) {
            text.push_str(&span.text);
            let line = |color| UnderlineStyle {
                thickness: px(1.0),
                color: Some(color),
                ..UnderlineStyle::default()
            };
            let linked = span.url.is_some();
            let mut font = if span.code {
                self.mono.clone()
            } else {
                self.font.clone()
            };
            font.weight = if span.bold {
                FontWeight::SEMIBOLD
            } else {
                look.weight
            };
            if span.italic {
                font.style = FontStyle::Italic;
            }
            runs.push(TextRun {
                len: span.text.len(),
                font,
                color: if linked { link } else { look.ink },
                background_color: span.code.then(|| self.ink.opacity(0.07)),
                underline: linked.then(|| line(link.opacity(0.4))),
                strikethrough: span.strike.then(|| StrikethroughStyle {
                    thickness: px(1.0),
                    color: Some(look.ink),
                }),
            });
        }
        (text, runs)
    }

    fn words(&mut self, spans: &[Span], look: Words) -> Div {
        let (text, runs) = self.runs(spans, look);
        let holder = div()
            .min_w_0()
            .text_size(px(look.size))
            .line_height(px((look.size * LINE).round()))
            .text_color(look.ink);
        if text.is_empty() {
            return holder;
        }
        let mut at = 0;
        let mut ranges = Vec::new();
        let mut urls = Vec::new();
        for span in spans {
            let end = at + span.text.len();
            if let Some(url) = &span.url {
                ranges.push(at..end);
                urls.push(url.clone());
            }
            at = end;
        }
        let words = StyledText::new(text).with_runs(runs);
        match self.links.clone().filter(|_| !urls.is_empty()) {
            None => holder.child(words),
            Some(emitter) => {
                let number = self.number();
                holder.child(
                    InteractiveText::new(self.id("words", number), words).on_click(
                        ranges,
                        move |index, _, _| {
                            if let Some(url) = urls.get(index) {
                                emitter.emit("link", &json!(url));
                            }
                        },
                    ),
                )
            }
        }
    }

    fn stack(&mut self, blocks: &[Block], depth: usize) -> Div {
        let gap = if depth == 0 {
            PARAGRAPH_GAP
        } else {
            LIST_GAP + 2.0
        };
        let drawn: Vec<AnyElement> = blocks
            .iter()
            .enumerate()
            .map(|(index, block)| self.block(block, index == 0, depth))
            .collect();
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(gap))
            .children(drawn)
    }

    fn block(&mut self, block: &Block, first: bool, depth: usize) -> AnyElement {
        match block {
            Block::Heading { level, spans } => {
                let look = Words {
                    size: markdown_heading_size(*level).max(reading_size()),
                    weight: FontWeight::SEMIBOLD,
                    ink: self.ink,
                };
                self.words(spans, look)
                    .when(!first, |heading| heading.mt(px(6.0)))
                    .into_any_element()
            }
            Block::Paragraph(spans) => self.words(spans, self.reading()).into_any_element(),
            Block::Code {
                text,
                language,
                colours,
            } => self.code(text, language.as_deref(), colours),
            Block::Math(formula) => self.formula(formula),
            Block::List(items) => self.list(items, depth),
            Block::Quote(blocks) => {
                let inner = self.stack(blocks, depth + 1);
                div()
                    .pl(px(11.0))
                    .border_l(px(3.0))
                    .border_color(self.line())
                    .child(inner)
                    .into_any_element()
            }
            Block::Callout(kind, blocks) => self.callout(*kind, blocks, depth),
            Block::Table(table) => self.table(table),
            Block::Footnotes(notes) => {
                let look = Words {
                    size: type_size::small(),
                    weight: FontWeight::NORMAL,
                    ink: self.quiet(),
                };
                let drawn: Vec<Div> = notes
                    .iter()
                    .map(|(mark, spans)| {
                        let mark = Span {
                            text: format!("{mark} "),
                            ..Span::default()
                        };
                        let spans: Vec<Span> =
                            std::iter::once(mark).chain(spans.iter().cloned()).collect();
                        self.words(&spans, look)
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .pt(px(8.0))
                    .border_t(px(THICK_HAIRLINE))
                    .border_color(self.line())
                    .children(drawn)
                    .into_any_element()
            }
            Block::Rule => div()
                .my(px(4.0))
                .h(px(THICK_HAIRLINE))
                .bg(self.line())
                .into_any_element(),
        }
    }

    fn list(&mut self, items: &[ListItem], depth: usize) -> AnyElement {
        let size = reading_size();
        let height = (size * LINE).round();
        let wide = items
            .iter()
            .any(|item| matches!(&item.marker, Marker::Number(number) if number.len() > 2));
        let drawn: Vec<Div> = items
            .iter()
            .map(|item| {
                let marker = match &item.marker {
                    Marker::Bullet => div()
                        .child(["•", "◦", "▪"][depth.min(2)])
                        .into_any_element(),
                    Marker::Number(number) => div()
                        .child(SharedString::from(number.clone()))
                        .into_any_element(),
                    Marker::Box(done) => {
                        let name = if *done {
                            "checkmark.square.fill"
                        } else {
                            "square"
                        };
                        symbol_icon(name.to_owned(), Icon::Check, 13.0, self.quiet())
                            .into_any_element()
                    }
                };
                let body = self.stack(&item.blocks, depth + 1);
                div()
                    .flex()
                    .items_start()
                    .gap(px(7.0))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_end()
                            .w(px(if wide { MARKER + 8.0 } else { MARKER }))
                            .h(px(height))
                            .text_size(px(size))
                            .text_color(self.quiet())
                            .child(marker),
                    )
                    .child(body.flex_1())
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(LIST_GAP))
            .children(drawn)
            .into_any_element()
    }

    fn code_color(&self, kind: Kind) -> Hsla {
        match kind {
            Kind::Plain => self.ink,
            Kind::Keyword => self.pick(0x7C4DBD, 0xC4A1F5),
            Kind::Text | Kind::Added => self.pick(0x2F7D4F, 0x8FCB9B),
            Kind::Comment => self.quiet(),
            Kind::Number => self.pick(0xB0612A, 0xE3A876),
            Kind::Key => self.pick(0x2F6DB5, 0x8DB8F0),
            Kind::Tag | Kind::Removed => self.pick(0xB23A48, 0xEE8F97),
        }
    }

    fn copy_button(&mut self, number: usize, text: &str) -> AnyElement {
        let copied = self.copied == Some(number);
        let label = SharedString::from(if copied { "Copied" } else { "Copy code" });
        let name = if copied { "checkmark" } else { "doc.on.doc" };
        let state = self.state.clone();
        let text = text.to_owned();
        let ink = self.ink;
        PushButton::surface(self.id("copy", number), label.clone(), move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            state.update(cx, |answer, cx| {
                answer.copied = Some(number);
                cx.notify();
                cx.spawn(async move |answer, cx| {
                    cx.background_executor().timer(COPIED).await;
                    let _ = answer.update(cx, |answer, cx| {
                        if answer.copied == Some(number) {
                            answer.copied = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            });
        })
        .tooltip(late_tooltip(label))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(24.0))
        .rounded(px(7.0))
        .hover(move |button| button.bg(ink.opacity(0.08)))
        .child(symbol_icon(name.to_owned(), Icon::Copy, 12.0, self.quiet()))
        .into_any_element()
    }

    fn code(
        &mut self,
        text: &str,
        language: Option<&str>,
        colours: &[(usize, Kind)],
    ) -> AnyElement {
        let number = self.number();
        let copy = self.copy_button(number, text);
        let runs: Vec<TextRun> = colours
            .iter()
            .map(|&(len, kind)| TextRun {
                len,
                font: self.mono.clone(),
                color: self.code_color(kind),
                background_color: None,
                underline: None,
                strikethrough: None,
            })
            .collect();
        let body = (!text.is_empty()).then(|| StyledText::new(text.to_owned()).with_runs(runs));
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .rounded(px(CORNER))
            .bg(self.ink.opacity(0.04))
            .border(px(THICK_HAIRLINE))
            .border_color(self.line())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl(px(12.0))
                    .pr(px(5.0))
                    .pt(px(4.0))
                    .text_size(px(type_size::caption()))
                    .font_family(crate::look::mono_font())
                    .text_color(self.quiet())
                    .child(SharedString::from(language.unwrap_or("text").to_owned()))
                    .child(copy),
            )
            .child(
                div()
                    .id(self.id("code", number))
                    .w_full()
                    .min_w_0()
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .child(
                        div()
                            .flex_none()
                            .px(px(12.0))
                            .pt(px(2.0))
                            .pb(px(11.0))
                            .text_size(px(type_size::small()))
                            .line_height(px((type_size::small() * 1.5).round()))
                            .whitespace_nowrap()
                            .children(body),
                    ),
            )
            .into_any_element()
    }

    fn callout(&mut self, kind: Callout, blocks: &[Block], depth: usize) -> AnyElement {
        let (name, icon, light, dark) = match kind {
            Callout::Note => ("Note", "info.circle", 0x3B82C4, 0x7DB4E8),
            Callout::Tip => ("Tip", "lightbulb", 0x2F9E6B, 0x74CFA2),
            Callout::Important => ("Important", "exclamationmark.bubble", 0x8B5CC7, 0xC09BEE),
            Callout::Warning => ("Warning", "exclamationmark.triangle", 0xA8700F, 0xE3B55C),
            Callout::Caution => ("Caution", "exclamationmark.octagon", 0xD2463C, 0xF08C84),
        };
        let tone = self.pick(light, dark);
        let inner = self.stack(blocks, depth + 1);
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .px(px(12.0))
            .py(px(9.0))
            .rounded(px(CORNER))
            .bg(tone.opacity(0.09))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(type_size::small()))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tone)
                    .child(symbol_icon(icon.to_owned(), Icon::Info, 13.0, tone))
                    .child(name),
            )
            .child(inner)
            .into_any_element()
    }

    fn wide(&self, spans: &[Span], look: Words) -> f32 {
        let (text, runs) = self.runs(spans, look);
        text.split('\n')
            .next()
            .filter(|line| line.len() == text.len() && !line.is_empty())
            .map(|_| {
                let shaped = self.window.text_system().shape_line(
                    SharedString::from(text.clone()),
                    px(look.size),
                    &runs,
                    None,
                );
                f32::from(shaped.width).ceil() + 1.0
            })
            .unwrap_or(if text.is_empty() {
                0.0
            } else {
                WIDEST_COLUMN / 2.0
            })
    }

    fn table(&mut self, table: &Table) -> AnyElement {
        let body = Words {
            size: type_size::body(),
            ..self.reading()
        };
        let head = Words {
            weight: FontWeight::SEMIBOLD,
            ..body
        };
        let widths: Vec<f32> = (0..table.align.len())
            .map(|column| {
                let cells = table.rows.iter().filter_map(|row| row.get(column));
                let widest = cells.map(|cell| self.wide(cell, body)).fold(0.0, f32::max);
                let header = table.header.get(column);
                let header = header.map_or(0.0, |cell| self.wide(cell, head));
                widest.max(header).min(WIDEST_COLUMN)
            })
            .collect();
        let least = |width: f32| width.min(NARROWEST_COLUMN);
        let narrowest = widths.iter().map(|width| least(*width)).sum::<f32>()
            + COLUMN_GAP * widths.len().saturating_sub(1) as f32;
        let line = self.line();
        let drawn: Vec<Div> = std::iter::once((&table.header, head))
            .chain(table.rows.iter().map(|row| (row, body)))
            .enumerate()
            .map(|(index, (row, look))| {
                let cells: Vec<Div> = row
                    .iter()
                    .zip(&widths)
                    .zip(&table.align)
                    .map(|((cell, width), align)| {
                        self.words(cell, look)
                            .flex_grow_0()
                            .flex_shrink_1()
                            .flex_basis(px(*width))
                            .min_w(px(least(*width)))
                            .when(*align == Align::Center, |cell| cell.text_center())
                            .when(*align == Align::Right, |cell| cell.text_right())
                    })
                    .collect();
                div()
                    .flex()
                    .items_start()
                    .gap(px(COLUMN_GAP))
                    .py(px(5.0))
                    .when(index > 0, |row| {
                        row.border_t(px(THICK_HAIRLINE)).border_color(line)
                    })
                    .children(cells)
            })
            .collect();
        let number = self.number();
        div()
            .id(self.id("table", number))
            .w_full()
            .min_w_0()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w_full()
                    .min_w(px(narrowest))
                    .children(drawn),
            )
            .into_any_element()
    }

    fn formula(&mut self, formula: &Math) -> AnyElement {
        let number = self.number();
        div()
            .id(self.id("formula", number))
            .w_full()
            .min_w_0()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .min_w_full()
                    .py(px(6.0))
                    .child(draw_math(formula, reading_size() + 2.0, self.ink).mx_auto()),
            )
            .into_any_element()
    }
}

fn glyphs(text: &str, size: f32) -> Div {
    div()
        .flex_none()
        .whitespace_nowrap()
        .text_size(px(size))
        .line_height(px((size * 1.3).round()))
        .child(SharedString::from(text.replace(' ', "\u{2005}")))
}

fn fence(mark: &str, size: f32, tall: f32) -> Option<Div> {
    let grown = if tall > 1.2 {
        size * (tall * 1.18).min(6.0)
    } else {
        size
    };
    (!mark.is_empty()).then(|| {
        glyphs(mark, grown)
            .line_height(px((grown * 1.1).round()))
            .when(tall > 1.2, |mark| {
                mark.relative()
                    .top(px(-grown * 0.08))
                    .font_weight(FontWeight::LIGHT)
            })
    })
}

fn draw_math(math: &Math, size: f32, ink: Hsla) -> Div {
    let small = (size * 0.7).max(9.0);
    let line = div().flex().flex_none().items_center();
    match math {
        Math::Text(text) if math::large_sign(text) => {
            glyphs(text, size * 1.45).line_height(px((size * 1.55).round()))
        }
        Math::Text(text) => glyphs(text, size),
        Math::Variable(text) => glyphs(text, size).italic(),
        Math::Row(inner) => line.children(inner.iter().map(|part| draw_math(part, size, ink))),
        Math::Fraction(over, under) => div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .mx(px(2.0))
            .child(draw_math(over, size * 0.94, ink).px(px(4.0)))
            .child(div().w_full().h(px(1.0)).bg(ink.opacity(0.8)))
            .child(draw_math(under, size * 0.94, ink).px(px(4.0))),
        Math::Root(index, inner) => {
            let tall = math::lines_tall(inner);
            line.items_end()
                .children(index.as_deref().map(|index| {
                    draw_math(index, small * 0.85, ink)
                        .self_start()
                        .mr(px(-size * 0.3))
                }))
                .children(fence("√", size, tall))
                .child(
                    draw_math(inner, size, ink)
                        .border_t(px(1.0))
                        .border_color(ink.opacity(0.8))
                        .px(px(2.0)),
                )
        }
        Math::Scripts {
            base,
            above,
            below,
            stacked: true,
        } => div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .mx(px(3.0))
            .children(above.as_deref().map(|above| draw_math(above, small, ink)))
            .child(draw_math(base, size, ink))
            .children(below.as_deref().map(|below| draw_math(below, small, ink))),
        Math::Scripts {
            base, above, below, ..
        } => {
            let shift = px((size * 0.75 * math::lines_tall(base)).round());
            let both = above.is_some() && below.is_some();
            line.child(draw_math(base, size, ink)).child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .items_start()
                    .children(above.as_deref().map(|above| {
                        draw_math(above, small, ink).when(!both, |part| part.mb(shift))
                    }))
                    .children(below.as_deref().map(|below| {
                        draw_math(below, small, ink).when(!both, |part| part.mt(shift))
                    })),
            )
        }
        Math::Fenced(open, inner, close) => {
            let tall = math::lines_tall(inner);
            line.children(fence(open, size, tall))
                .child(draw_math(inner, size, ink))
                .children(fence(close, size, tall))
        }
        Math::Grid { rows, aligned } => {
            let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
            let nothing = Math::Row(Vec::new());
            let cells = rows.iter().flat_map(|row| {
                (0..columns).map(|column| {
                    let cell = draw_math(row.get(column).unwrap_or(&nothing), size, ink);
                    div().flex().flex_none().items_center().map(|holder| {
                        if *aligned && column % 2 == 0 && columns > 1 {
                            holder.justify_end()
                        } else if *aligned || columns == 1 {
                            holder
                        } else {
                            holder.justify_center()
                        }
                        .child(cell)
                    })
                })
            });
            div()
                .grid()
                .flex_none()
                .grid_cols_max_content(columns as u16)
                .gap_x(px(if *aligned { 2.0 } else { 14.0 }))
                .gap_y(px(5.0))
                .children(cells)
        }
        Math::Boxed(inner) => div()
            .flex_none()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(ink.opacity(0.5))
            .line_height(relative(1.0))
            .child(draw_math(inner, size, ink)),
    }
}
