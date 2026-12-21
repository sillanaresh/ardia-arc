use ardia_theme::tokens::space;
use gpui::{
    AnyElement, App, FontWeight, Hsla, IntoElement, MouseButton, SharedString, Window, canvas,
    deferred, div, point, prelude::*,
};

use super::{MenuEntry, MenuItem, MenuKeyOutcome, MenuKeys, Msg, menu_key_open, sections, slots};
use crate::look::Palette;
use crate::msg::Emit;
use crate::popovers::arc_menu;
use crate::popovers::menu_items;
use crate::primitives::controls::surface;
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::type_size;
use crate::scale::px;
use crate::window::chrome::Chrome;

pub const SIDE: f32 = 10.0;
pub const ABOVE_BOTTOM: f32 = 54.0;
pub const WIDTH: f32 = 210.0;
const RADIUS: f32 = 12.0;
const PADDING: (f32, f32) = (8.0, 10.0);
const ROW: f32 = 40.0;
const ROW_INSET: f32 = 8.0;
const ROW_RADIUS: f32 = 7.0;
const LINE_ROOM: f32 = 8.0;
const LINE_INSET: f32 = 12.0;
const GLYPH: f32 = 22.0;
const GLYPH_LEFT: f32 = 9.0;
const TITLE_LEFT: f32 = 42.0;
const SHORTCUT_RIGHT: f32 = 12.0;
const SHORTCUT_INK: f32 = 0.4;
const SELECTED_INK: f32 = 0.2;
const TAIL: (f32, f32) = (14.0, 6.0);
const TAIL_RIGHT: f32 = 9.5;

pub fn entries(c: &Chrome) -> Vec<MenuEntry> {
    let mut stock = menu_items::sidebar_menu(c.state, c.window);
    let mut from_sidebar = |key: &str, title: &'static str, glyph: Icon| {
        let MenuEntry::Item(mut item) = arc_menu::take(&mut stock, key)? else {
            return None;
        };
        item.title = title.into();
        Some(item.icon(glyph).entry())
    };
    let folder = from_sidebar("newGroup", "New Folder", Icon::NewFolder);
    let split = from_sidebar("newTabInSplit", "New Split", Icon::NewSplit);
    let tab = from_sidebar("newTab", "New Tab", Icon::NewTabSquare);
    let space = (!c.window.profile_id.is_incognito()).then(|| {
        MenuItem::new("newProfile", "New Space")
            .icon(Icon::NewSpace)
            .msg(Msg::command("newProfile"))
            .entry()
    });
    sections(vec![
        space.into_iter().chain(folder).collect(),
        split.into_iter().chain(tab).collect(),
    ])
}

fn pick(emit: &Emit, item: &MenuItem, window: &mut Window, cx: &mut App) {
    crate::press_telemetry::note_menu_pick(&item.key);
    emit.send(Msg::Menu(None), window, cx);
    for msg in item.msgs.iter().cloned() {
        emit.send(msg, window, cx);
    }
}

pub fn layer(c: &Chrome) -> AnyElement {
    let sidebar = c.layout.peek.or(c.layout.sidebar);
    let (x, bottom) = sidebar.map_or((0.0, c.layout.height), |rect| (rect.x, rect.y + rect.h));
    let accent =
        crate::sidebar::group_list::folder_icon::arc_strong_tint(&c.look.theme.window_tint)
            .unwrap_or_else(|| c.look.theme.power_up_hue());
    deferred(
        div()
            .absolute()
            .left(px(x + SIDE))
            .bottom(px(c.layout.height - bottom + ABOVE_BOTTOM))
            .w(px(WIDTH.max(c.layout.sidebar_width - 2.0 * SIDE)))
            .child(NewCard {
                entries: std::rc::Rc::new(entries(c)),
                p: *c.p,
                emit: c.emit.clone(),
                accent: crate::primitives::theme_bridge::hsla(accent),
            }),
    )
    .with_priority(3)
    .into_any_element()
}

#[derive(IntoElement)]
struct NewCard {
    entries: std::rc::Rc<Vec<MenuEntry>>,
    p: Palette,
    emit: Emit,
    accent: Hsla,
}

impl NewCard {
    fn row(
        &self,
        item: &MenuItem,
        index: usize,
        selected: bool,
        keys: &gpui::Entity<MenuKeys>,
    ) -> AnyElement {
        let p = &self.p;
        let key = item.key.clone();
        let usable = item.enabled && !item.msgs.is_empty();
        let emit = self.emit.clone();
        let picked = item.clone();
        let keys = keys.clone();
        div()
            .id(SharedString::from(format!("new-card-{key}")))
            .debug_selector(move || format!("new-card-{key}"))
            .relative()
            .h(px(ROW))
            .mx(px(ROW_INSET))
            .rounded(px(ROW_RADIUS))
            .flex()
            .items_center()
            .pl(px(TITLE_LEFT))
            .pr(px(SHORTCUT_RIGHT))
            .when(!usable, |row| {
                row.opacity(ardia_theme::tokens::DISABLED_OPACITY)
            })
            .when(selected && usable, |row| {
                row.bg(self.accent.opacity(SELECTED_INK))
            })
            .when(usable, |row| {
                row.on_hover(move |hovered, _, cx| {
                    if *hovered {
                        keys.update(cx, |keys, cx| {
                            keys.path = vec![index];
                            cx.notify();
                        });
                    }
                })
                .on_click(move |_, window, cx| pick(&emit, &picked, window, cx))
            })
            .children(item.icon.map(|glyph| {
                div()
                    .absolute()
                    .left(px(GLYPH_LEFT))
                    .top(px((ROW - GLYPH) / 2.0))
                    .child(icon(glyph, GLYPH, p.text))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(type_size::body()))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(SharedString::from(crate::i18n::tr(&item.title).to_owned())),
            )
            .children(item.shortcut.clone().map(|shortcut| {
                div()
                    .flex_none()
                    .pl(px(space::M))
                    .text_size(px(type_size::body()))
                    .text_color(self.accent.opacity(SHORTCUT_INK))
                    .child(shortcut)
            }))
            .into_any_element()
    }

    fn line(&self) -> AnyElement {
        div()
            .h(px(1.0))
            .mx(px(LINE_INSET))
            .my(px(LINE_ROOM))
            .bg(self.accent.opacity(SELECTED_INK))
            .into_any_element()
    }
}

impl RenderOnce for NewCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let keys = window.use_keyed_state("new-card-keys", cx, |_, cx| MenuKeys::new(cx));
        slots::focus_menu(&keys, &self.emit, true, window, cx);
        let first = self
            .entries
            .iter()
            .rposition(|entry| matches!(entry, MenuEntry::Item(_)))
            .unwrap_or(0);
        let selected = keys.read(cx).path.first().copied().unwrap_or(first);
        let focus = keys.read(cx).focus.clone();
        let rows: Vec<AnyElement> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| match entry {
                MenuEntry::Item(item) => Some(self.row(item, index, index == selected, &keys)),
                MenuEntry::Separator => Some(self.line()),
                _ => None,
            })
            .collect();
        let on_key = {
            let (entries, emit) = (self.entries.clone(), self.emit.clone());
            move |event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut App| {
                match menu_key_open(&entries, &[selected], &[], event.keystroke.key.as_str()) {
                    MenuKeyOutcome::Ignored => return,
                    MenuKeyOutcome::Moved(path) => keys.update(cx, |keys, cx| {
                        keys.path = path;
                        cx.notify();
                    }),
                    MenuKeyOutcome::Close => emit.send(Msg::Menu(None), window, cx),
                    MenuKeyOutcome::Pick(picked) => {
                        if let Some(MenuEntry::Item(item)) =
                            picked.last().and_then(|index| entries.get(*index))
                        {
                            pick(&emit, item, window, cx);
                        }
                    }
                }
                cx.stop_propagation();
            }
        };
        surface(false, RADIUS, &self.p)
            .id("new-card")
            .debug_selector(|| "new-card".into())
            .occlude()
            .track_focus(&focus)
            .on_key_down(on_key)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .pt(px(PADDING.0))
            .pb(px(PADDING.1))
            .children(rows)
            .child(tail(self.p.theme_panel))
    }
}

fn tail(fill: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let mut path = gpui::PathBuilder::fill();
            path.move_to(bounds.origin);
            path.line_to(point(bounds.origin.x + bounds.size.width, bounds.origin.y));
            path.line_to(point(
                bounds.origin.x + bounds.size.width / 2.0,
                bounds.origin.y + bounds.size.height,
            ));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, fill);
            }
        },
    )
    .absolute()
    .right(px(TAIL_RIGHT))
    .bottom(px(-TAIL.1))
    .w(px(TAIL.0))
    .h(px(TAIL.1))
}
