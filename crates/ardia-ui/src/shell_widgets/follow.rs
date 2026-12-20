use ardia_shell::{NativeWidget, WidgetContext};
use gpui::{AnyElement, App, ScrollHandle, Window, div, prelude::*, px};

use super::styled;

const AT_END: f32 = 1.0;

pub struct FollowScrollWidget;

#[derive(Default)]
struct Follow {
    handle: ScrollHandle,
    jumped: Option<f64>,
}

impl Follow {
    fn settle(&mut self, jump: Option<f64>) -> ScrollHandle {
        let left = self.handle.max_offset().y + self.handle.offset().y;
        if left <= px(AT_END) || self.jumped != jump {
            self.handle.scroll_to_bottom();
        }
        self.jumped = jump;
        self.handle.clone()
    }
}

impl NativeWidget for FollowScrollWidget {
    fn props_type(&self) -> &str {
        "{ jump?: number }"
    }

    fn doc(&self) -> Option<&str> {
        Some(
            "A scrolling column for a chat. It opens at its end and follows new content until the reader scrolls up. A new jump number brings it back to the end.",
        )
    }

    fn render(&self, cx: WidgetContext<'_>, window: &mut Window, app: &mut App) -> AnyElement {
        let state = window.use_keyed_state(cx.id.clone(), app, |_, _| Follow::default());
        let jump = cx.prop_f64("jump");
        let handle = state.update(app, |follow, _| follow.settle(jump));
        styled(
            div()
                .id(cx.id.clone())
                .debug_selector(|| "shell-follow-scroll".to_owned())
                .flex()
                .flex_col()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&handle),
            cx.style,
        )
        .children(cx.children)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Render, TestAppContext, point};

    struct Chat {
        follow: Follow,
        tall: f32,
        jump: f64,
    }

    impl Render for Chat {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let handle = self.follow.settle(Some(self.jump));
            div()
                .id("chat")
                .h(px(100.0))
                .w(px(100.0))
                .overflow_y_scroll()
                .track_scroll(&handle)
                .child(div().h(px(self.tall)).w_full().flex_none())
        }
    }

    #[gpui::test]
    fn a_chat_follows_its_end_until_the_reader_scrolls_up(cx: &mut TestAppContext) {
        let (chat, cx) = cx.add_window_view(|_, _| Chat {
            follow: Follow::default(),
            tall: 300.0,
            jump: 0.0,
        });
        let grow = |cx: &mut gpui::VisualTestContext, tall: f32, jump: f64| {
            chat.update(cx, |chat, cx| {
                chat.tall = tall;
                chat.jump = jump;
                cx.notify();
            });
            cx.run_until_parked();
            chat.read_with(cx, |chat, _| chat.follow.handle.offset().y)
        };
        assert_eq!(grow(cx, 300.0, 0.0), px(-200.0));
        assert_eq!(grow(cx, 400.0, 0.0), px(-300.0));
        chat.read_with(cx, |chat, _| {
            chat.follow.handle.set_offset(point(px(0.0), px(-40.0)))
        });
        assert_eq!(grow(cx, 500.0, 0.0), px(-40.0));
        assert_eq!(grow(cx, 600.0, 1.0), px(-500.0));
    }
}
