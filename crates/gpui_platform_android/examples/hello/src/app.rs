use gpui::{App, Context, Window, WindowOptions, div, hsla, prelude::*, px, rgb, uniform_list};

const ROWS: usize = 200;

struct Hello {
    taps: usize,
}

impl Render for Hello {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let scale = window.scale_factor();
        div()
            .id("root")
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(0x14161c))
            .text_color(rgb(0xe6e8ee))
            .child(div().text_2xl().child("GPUI on Android"))
            .child(div().text_sm().text_color(rgb(0x8d93a5)).child(format!(
                "{}x{} dp at {scale:.2}x",
                f32::from(viewport.width) as i32,
                f32::from(viewport.height) as i32
            )))
            .child(
                div()
                    .id("tap")
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .bg(rgb(0x3b6cff))
                    .active(|style| style.bg(rgb(0x2a4fc0)))
                    .text_lg()
                    .child(format!("Taps: {}", self.taps))
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.taps += 1;
                        cx.notify();
                    })),
            )
            .child(
                uniform_list(
                    "rows",
                    ROWS,
                    cx.processor(|_this, range: std::ops::Range<usize>, _window, _cx| {
                        range
                            .map(|ix| {
                                div()
                                    .id(ix)
                                    .h(px(48.))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .rounded_md()
                                    .bg(if ix % 2 == 0 {
                                        hsla(0.62, 0.2, 0.16, 1.0)
                                    } else {
                                        hsla(0.62, 0.2, 0.19, 1.0)
                                    })
                                    .child(format!("Row {ix}"))
                            })
                            .collect()
                    }),
                )
                .flex_1(),
            )
    }
}

pub(crate) fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|_| Hello { taps: 0 })
        })
        .detach_and_log_err(cx);
    });
}
