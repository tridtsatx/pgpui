//! A minimal text field, single or multi-line, built on GPUI's `EntityInputHandler`: everything
//! the soft keyboard sends (commit, composition, autocorrect, delete, selection moves) reaches it
//! through the platform's input handler, nothing here knows about Android.
//!
//! Deliberately small: no scrolling, no drag selection, character (not grapheme) cursor steps.

use std::ops::Range;

use gpui::{
    App, Autocapitalize, Bounds, Context, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, GlobalElementId, IntoElement, LayoutId,
    MouseButton, MouseDownEvent, PaintQuad, Pixels, Point, Render, SharedString, Style, TextAlign,
    TextInputAction, TextInputConfiguration, TextRun, UTF16Selection, UnderlineStyle, Window,
    WrappedLine, actions, div, fill, hsla, point, prelude::*, px, relative, rgb, rgba, size,
};

actions!(text_field, [Backspace, Delete, Left, Right, Home, End]);

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        gpui::KeyBinding::new("backspace", Backspace, Some("TextField")),
        gpui::KeyBinding::new("delete", Delete, Some("TextField")),
        gpui::KeyBinding::new("left", Left, Some("TextField")),
        gpui::KeyBinding::new("right", Right, Some("TextField")),
        gpui::KeyBinding::new("home", Home, Some("TextField")),
        gpui::KeyBinding::new("end", End, Some("TextField")),
    ]);
}

pub(crate) struct TextField {
    focus: FocusHandle,
    content: String,
    /// Byte offsets into `content`.
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    multiline: bool,
    placeholder: SharedString,
    /// What the last paint laid out, for hit testing and the IME's geometry queries.
    layout: Option<Layout>,
}

struct Layout {
    bounds: Bounds<Pixels>,
    line_height: Pixels,
    /// Each paragraph with the byte offset where it starts in the content.
    lines: Vec<(usize, WrappedLine)>,
}

impl TextField {
    pub(crate) fn new(multiline: bool, placeholder: &str, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            content: String::new(),
            selected: 0..0,
            reversed: false,
            marked: None,
            multiline,
            placeholder: placeholder.to_string().into(),
            layout: None,
        }
    }

    pub(crate) fn text(&self) -> &str {
        &self.content
    }

    /// Inserts at the cursor, as typing would.
    pub(crate) fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, text, window, cx);
    }

    fn cursor(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected = offset..offset;
        self.reversed = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn previous(&self, offset: usize) -> usize {
        self.content[..offset]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    fn next(&self, offset: usize) -> usize {
        self.content[offset..]
            .chars()
            .next()
            .map_or(offset, |ch| offset + ch.len_utf8())
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.selected = self.previous(self.cursor())..self.cursor();
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.selected = self.cursor()..self.next(self.cursor());
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        let target = if self.selected.is_empty() {
            self.previous(self.cursor())
        } else {
            self.selected.start
        };
        self.move_to(target, window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        let target = if self.selected.is_empty() {
            self.next(self.cursor())
        } else {
            self.selected.end
        };
        self.move_to(target, window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn on_tap(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        window.request_virtual_keyboard();
        let index = self.index_at(event.position);
        self.move_to(index, window, cx);
        cx.stop_propagation();
    }

    /// The byte offset nearest to a window position.
    fn index_at(&self, position: Point<Pixels>) -> usize {
        let Some(layout) = &self.layout else {
            return self.content.len();
        };
        let local = position - layout.bounds.origin;
        let mut top = Pixels::ZERO;
        for (start, line) in &layout.lines {
            let height = line.size(layout.line_height).height;
            if local.y < top + height {
                let offset = line
                    .closest_index_for_position(point(local.x, local.y - top), layout.line_height)
                    .unwrap_or_else(|offset| offset);
                return start + offset;
            }
            top += height;
        }
        self.content.len()
    }

    fn utf16_offset(&self, byte: usize) -> usize {
        self.content[..byte.min(self.content.len())]
            .encode_utf16()
            .count()
    }

    fn byte_offset(&self, utf16: usize) -> usize {
        let mut units = 0;
        for (index, ch) in self.content.char_indices() {
            if units >= utf16 {
                return index;
            }
            units += ch.len_utf16();
        }
        self.content.len()
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.utf16_offset(range.start)..self.utf16_offset(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.byte_offset(range.start)..self.byte_offset(range.end)
    }

    /// Replaces `range`, keeping a single-line field free of line breaks.
    fn splice(&mut self, range: Range<usize>, text: &str) -> usize {
        let text = if self.multiline {
            text.to_string()
        } else {
            text.replace(['\n', '\r'], " ")
        };
        self.content.replace_range(range.clone(), &text);
        range.start + text.len()
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        *adjusted = Some(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected),
            reversed: self.reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .map(|range| self.range_from_utf16(&range))
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());
        let end = self.splice(range, text);
        self.selected = end..end;
        self.reversed = false;
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        selected_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .map(|range| self.range_from_utf16(&range))
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());
        let start = range.start;
        let end = self.splice(range, text);
        self.marked = (end > start).then_some(start..end);
        // The selection is relative to the inserted text.
        self.selected = match selected_utf16 {
            Some(selected) => {
                let base = self.utf16_offset(start);
                self.byte_offset(base + selected.start)..self.byte_offset(base + selected.end)
            }
            None => end..end,
        };
        self.reversed = false;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected = self.range_from_utf16(&range_utf16);
        self.reversed = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.utf16_offset(self.index_at(position)))
    }

    fn text_input_configuration(
        &mut self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> TextInputConfiguration {
        TextInputConfiguration {
            autocorrect: true,
            autocapitalize: Autocapitalize::Sentences,
            suggestions: true,
            input_action: if self.multiline {
                TextInputAction::Enter
            } else {
                TextInputAction::Done
            },
        }
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let height = if self.multiline { px(144.) } else { px(44.) };
        div()
            .key_context("TextField")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_tap))
            .w_full()
            .h(height)
            .flex_none()
            .px_3()
            .py(px(10.))
            .rounded_lg()
            .border_1()
            .border_color(if self.focus.is_focused(window) {
                rgb(0x6c8cff)
            } else {
                rgb(0x2c3140)
            })
            .bg(rgb(0x1d212b))
            .text_size(px(18.))
            .line_height(px(24.))
            .overflow_hidden()
            .child(FieldElement { field: cx.entity() })
    }
}

struct FieldElement {
    field: Entity<TextField>,
}

struct Prepaint {
    layout: Layout,
    selection: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
}

impl Element for FieldElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let field = self.field.read(cx);
        let style = window.text_style();
        let empty = field.content.is_empty();
        let text: SharedString = if empty {
            field.placeholder.clone()
        } else {
            field.content.clone().into()
        };
        let color = if empty {
            hsla(0., 0., 1., 0.35)
        } else {
            style.color
        };
        let run = TextRun {
            len: text.len(),
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        // The composition being typed is underlined.
        let runs = match field.marked.as_ref().filter(|_| !empty) {
            Some(marked) => [
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.len(),
                    underline: Some(UnderlineStyle {
                        color: Some(color),
                        thickness: px(1.),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: text.len() - marked.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect(),
            None => vec![run],
        };
        let line_height = window.line_height();
        let wrap = field.multiline.then_some(bounds.size.width);
        let shaped = window
            .text_system()
            .shape_text(
                text,
                style.font_size.to_pixels(window.rem_size()),
                &runs,
                wrap,
                None,
            )
            .unwrap_or_default();
        let mut start = 0;
        let lines: Vec<(usize, WrappedLine)> = shaped
            .into_iter()
            .map(|line| {
                let entry = (start, line);
                start += entry.1.len() + 1;
                entry
            })
            .collect();
        let layout = Layout {
            bounds,
            line_height,
            lines,
        };

        let to_window = |index: usize| bounds.origin + layout.position_of(index, empty);
        let cursor_at = field.cursor();
        let (selection, cursor) = if field.selected.is_empty() {
            let at = to_window(cursor_at);
            let quad = fill(Bounds::new(at, size(px(2.), line_height)), rgb(0x6c8cff));
            (Vec::new(), Some(quad))
        } else {
            let (from, to) = (
                to_window(field.selected.start),
                to_window(field.selected.end),
            );
            (selection_quads(from, to, bounds, line_height), None)
        };
        Prepaint {
            layout,
            selection,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.field.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.field.clone()),
            cx,
        );
        for quad in prepaint.selection.drain(..) {
            window.paint_quad(quad);
        }
        let mut top = Pixels::ZERO;
        for (_, line) in &prepaint.layout.lines {
            let origin = bounds.origin + point(Pixels::ZERO, top);
            line.paint(
                origin,
                prepaint.layout.line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            )
            .ok();
            top += line.size(prepaint.layout.line_height).height;
        }
        if focus.is_focused(window)
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }
        let layout = std::mem::replace(
            &mut prepaint.layout,
            Layout {
                bounds,
                line_height: Pixels::ZERO,
                lines: Vec::new(),
            },
        );
        self.field
            .update(cx, |field, _| field.layout = Some(layout));
    }
}

impl Layout {
    /// Where a byte offset sits, relative to the element's origin. The placeholder has no
    /// positions: the cursor stays at the start.
    fn position_of(&self, index: usize, placeholder: bool) -> Point<Pixels> {
        if placeholder {
            return Point::default();
        }
        let mut top = Pixels::ZERO;
        for (start, line) in &self.lines {
            if index <= start + line.len() {
                let local = line
                    .position_for_index(index - start, self.line_height)
                    .unwrap_or_default();
                return point(local.x, top + local.y);
            }
            top += line.size(self.line_height).height;
        }
        point(Pixels::ZERO, top)
    }
}

/// Highlight rectangles from one window position to another: the rest of the first row, the
/// whole rows between, the start of the last.
fn selection_quads(
    from: Point<Pixels>,
    to: Point<Pixels>,
    bounds: Bounds<Pixels>,
    line_height: Pixels,
) -> Vec<PaintQuad> {
    let color = rgba(0x3b6cff66);
    let row = |y: Pixels, left: Pixels, right: Pixels| {
        fill(
            Bounds::from_corners(point(left, y), point(right, y + line_height)),
            color,
        )
    };
    if from.y == to.y {
        return vec![row(from.y, from.x, to.x)];
    }
    let mut quads = vec![row(from.y, from.x, bounds.right())];
    let mut y = from.y + line_height;
    while y < to.y {
        quads.push(row(y, bounds.left(), bounds.right()));
        y += line_height;
    }
    quads.push(row(to.y, bounds.left(), to.x));
    quads
}
