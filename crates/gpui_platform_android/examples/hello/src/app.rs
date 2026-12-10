use gpui::{
    App, BackGestureEvent, BackGesturePhase, Context, Entity, FocusHandle, Focusable, MouseButton,
    Window, WindowOptions, div, prelude::*, px, rgb,
};

use crate::text_field::{self, TextField};

struct Hello {
    single: Entity<TextField>,
    area: Entity<TextField>,
    root_focus: FocusHandle,
    /// What the Paste button last read from the system clipboard.
    clipboard: String,
    backs: usize,
}

impl Hello {
    fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.single.read(cx).text().to_string();
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        window.focus(&self.root_focus, cx);
        cx.notify();
    }

    fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        self.area
            .update(cx, |area, cx| area.insert(&text, window, cx));
        self.clipboard = text;
        window.focus(&self.root_focus, cx);
        cx.notify();
    }
}

fn button(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_1()
        .py_3()
        .flex()
        .justify_center()
        .rounded_lg()
        .bg(rgb(0x3b6cff))
        .active(|style| style.bg(rgb(0x2a4fc0)))
        .text_lg()
        .child(label)
}

impl Render for Hello {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let insets = window.insets();
        let pad = insets.effective();
        let viewport = window.viewport_size();
        let edges = |label: &str, e: &gpui::Edges<gpui::Pixels>| {
            format!(
                "{label} L{} T{} R{} B{}",
                f32::from(e.left) as i32,
                f32::from(e.top) as i32,
                f32::from(e.right) as i32,
                f32::from(e.bottom) as i32
            )
        };
        div()
            .id("root")
            .track_focus(&self.root_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| window.focus(&this.root_focus, cx)),
            )
            .on_back_gesture(cx.listener(|this, event: &BackGestureEvent, _, cx| {
                if event.phase == BackGesturePhase::Committed {
                    this.backs += 1;
                    cx.notify();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .pt(pad.top + px(12.))
            .pb(pad.bottom + px(12.))
            .pl(pad.left + px(16.))
            .pr(pad.right + px(16.))
            .bg(rgb(0x14161c))
            .text_color(rgb(0xe6e8ee))
            .child(div().text_2xl().child("GPUI text input"))
            .child(div().text_sm().text_color(rgb(0x8d93a5)).child(format!(
                "{}x{} dp\n{}\n{}",
                f32::from(viewport.width) as i32,
                f32::from(viewport.height) as i32,
                edges("safe", &insets.safe_area),
                edges("ime", &insets.ime),
            )))
            .child(self.single.clone())
            .child(self.area.clone())
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        button("copy", "Copy")
                            .on_click(cx.listener(|this, _, window, cx| this.copy(window, cx))),
                    )
                    .child(
                        button("paste", "Paste")
                            .on_click(cx.listener(|this, _, window, cx| this.paste(window, cx))),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x8d93a5))
                    .child(format!("clipboard: {:?}", self.clipboard)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x8d93a5))
                    .child(format!("back pressed: {}", self.backs)),
            )
    }
}

impl Focusable for Hello {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.root_focus.clone()
    }
}

pub(crate) fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        text_field::bind_keys(cx);
        cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|cx| Hello {
                single: cx.new(|cx| TextField::new(false, "Single line", cx)),
                area: cx.new(|cx| TextField::new(true, "Multi-line text", cx)),
                root_focus: cx.focus_handle(),
                clipboard: String::new(),
                backs: 0,
            })
        })
        .detach_and_log_err(cx);
    });
}
