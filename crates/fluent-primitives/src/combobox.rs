use fluent_core::TextRampExt;
use std::sync::{Arc, Mutex};

use fluent_core::{Theme, ThemeProvider as _};
use gpui::{
    anchored, canvas, deferred, div, point, prelude::*, px, svg, Anchor, App, Bounds, ClickEvent,
    Context, CursorStyle, FocusHandle, Focusable, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, Pixels, Point, Render, SharedString, Window,
};

#[derive(Clone, Debug)]
/// A Fluent primitive for representing combobox option in an interface.
pub struct ComboboxOption {
    /// The value value.
    pub value: SharedString,
    /// The label value.
    pub label: SharedString,
}

impl ComboboxOption {
    /// Creates a new instance for use in a Fluent interface.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// A searchable dropdown that supports typed filtering and freeform text.
#[allow(clippy::type_complexity)]
pub struct Combobox {
    options: Vec<ComboboxOption>,
    value: Option<SharedString>,
    query: String,
    placeholder: SharedString,
    disabled: bool,
    error: bool,
    field_validation: crate::FieldValidationState,
    freeform: bool,
    open: bool,
    closing: bool,
    motion_epoch: u64,
    highlighted: usize,
    list_scroll: gpui::ScrollHandle,
    focus_handle: Option<FocusHandle>,
    a11y_name: Option<SharedString>,
    a11y_description: Option<SharedString>,
    drop_origin: Point<Pixels>,
    trigger_bounds: Arc<Mutex<Option<Bounds<Pixels>>>>,
    observing_theme: bool,
    on_select: Option<Box<dyn Fn(SharedString, &mut App) + 'static>>,
}

impl Default for Combobox {
    fn default() -> Self {
        Self {
            options: Vec::new(),
            value: None,
            query: String::new(),
            placeholder: "Select or type".into(),
            disabled: false,
            error: false,
            field_validation: crate::FieldValidationState::None,
            freeform: false,
            open: false,
            closing: false,
            motion_epoch: 0,
            highlighted: 0,
            list_scroll: gpui::ScrollHandle::new(),
            focus_handle: None,
            a11y_name: None,
            a11y_description: None,
            drop_origin: point(px(0.0), px(0.0)),
            trigger_bounds: Arc::new(Mutex::new(None)),
            observing_theme: false,
            on_select: None,
        }
    }
}

impl Combobox {
    /// Creates a new instance for use in a Fluent interface.
    pub fn new() -> Self {
        Self::default()
    }

    /// The accessible name announced by assistive technology. A [`crate::Field`]
    /// label overrides it.
    pub fn accessible_name(mut self, name: impl Into<SharedString>) -> Self {
        self.a11y_name = Some(name.into());
        self
    }

    /// Sets the options configuration for this control.
    pub fn options(mut self, options: impl IntoIterator<Item = ComboboxOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    /// Sets the option configuration for this control.
    pub fn option(
        mut self,
        value: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        self.options.push(ComboboxOption::new(value, label));
        self
    }

    /// Returns the current selected.
    pub fn selected(mut self, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        self.query = self
            .options
            .iter()
            .find(|option| option.value == value)
            .map(|option| option.label.to_string())
            .unwrap_or_else(|| value.to_string());
        self.value = Some(value);
        self
    }

    /// Sets the placeholder configuration for this control.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets the disabled configuration for this control.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the control as invalid: danger border, like
    /// [`crate::TextInput::error`]. A [`crate::Field`] validation state wins.
    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    /// Border colour for the current state.
    fn border_color(&self, colors: &fluent_core::ColorScheme, focused: bool) -> gpui::Hsla {
        match self.field_validation {
            crate::FieldValidationState::Error => colors.status_error,
            crate::FieldValidationState::Warning => colors.status_warning,
            crate::FieldValidationState::Success => colors.status_success,
            crate::FieldValidationState::None if self.error => colors.status_error,
            crate::FieldValidationState::None if focused => colors.accent,
            crate::FieldValidationState::None => colors.stroke_neutral,
        }
    }

    /// Sets the freeform configuration for this control.
    pub fn freeform(mut self, freeform: bool) -> Self {
        self.freeform = freeform;
        self
    }

    /// Returns the current query.
    pub fn query(mut self, query: impl Into<SharedString>) -> Self {
        self.query = query.into().to_string();
        self
    }

    /// Registers a handler for select events.
    pub fn on_select(mut self, f: impl Fn(SharedString, &mut App) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    /// Sets the selected value configuration for this control.
    pub fn selected_value(&self) -> Option<&SharedString> {
        self.value.as_ref()
    }

    fn focus_handle(&mut self, cx: &mut Context<Self>) -> FocusHandle {
        self.focus_handle
            .get_or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    fn filtered_options(&self) -> Vec<ComboboxOption> {
        if self.query.is_empty() {
            return self.options.clone();
        }
        let needle = self.query.to_lowercase();
        self.options
            .iter()
            .filter(|option| option.label.to_lowercase().contains(&needle))
            .cloned()
            .collect()
    }

    fn select_option(&mut self, option: ComboboxOption, cx: &mut Context<Self>) {
        self.value = Some(option.value.clone());
        self.query = option.label.to_string();
        self.highlighted = 0;
        if let Some(f) = &self.on_select {
            f(option.value, cx);
        }
        self.close_popup(cx);
    }

    fn commit_freeform(&mut self, cx: &mut Context<Self>) {
        if !self.freeform || self.query.is_empty() {
            self.close_popup(cx);
            return;
        }

        let value = SharedString::from(self.query.clone());
        self.value = Some(value.clone());
        self.highlighted = 0;
        if let Some(f) = &self.on_select {
            f(value, cx);
        }
        self.close_popup(cx);
    }

    fn open_popup(&mut self, cx: &mut Context<Self>) {
        if !self.open || self.closing {
            self.motion_epoch = self.motion_epoch.wrapping_add(1);
        }
        self.open = true;
        self.closing = false;
        cx.notify();
    }

    fn close_popup(&mut self, cx: &mut Context<Self>) {
        if !self.open || self.closing {
            return;
        }

        let duration = cx.theme().motion().popup_exit_duration();
        if duration.is_zero() || cx.reduce_motion() {
            self.open = false;
            self.closing = false;
            self.motion_epoch = self.motion_epoch.wrapping_add(1);
            cx.notify();
            return;
        }

        self.closing = true;
        self.motion_epoch = self.motion_epoch.wrapping_add(1);
        let epoch = self.motion_epoch;

        cx.spawn(
            move |combo: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    cx.background_executor().timer(duration).await;
                    combo
                        .update(&mut cx, move |combo, cx| {
                            if combo.motion_epoch == epoch && combo.closing {
                                combo.open = false;
                                combo.closing = false;
                                cx.notify();
                            }
                        })
                        .ok();
                }
            },
        )
        .detach();

        cx.notify();
    }

    fn update_origin(&mut self, fallback: Point<Pixels>) {
        self.drop_origin = self
            .trigger_bounds
            .lock()
            .ok()
            .and_then(|slot| *slot)
            .map(|bounds| point(bounds.origin.x, bounds.origin.y + bounds.size.height))
            .unwrap_or(fallback);
    }

    fn handle_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if crate::focus::handle_tab_navigation(ev, window, cx) {
            cx.notify();
            return;
        }

        if self.disabled || self.closing {
            return;
        }

        match ev.keystroke.key.as_str() {
            "backspace" => {
                self.query.pop();
                self.open_popup(cx);
                self.highlighted = 0;
            }
            "escape" => {
                self.close_popup(cx);
            }
            "down" => {
                let len = self.filtered_options().len();
                if len > 0 {
                    self.open_popup(cx);
                    self.highlighted = (self.highlighted + 1).min(len - 1);
                }
            }
            "home" => {
                if !self.filtered_options().is_empty() {
                    self.open_popup(cx);
                    self.highlighted = 0;
                }
            }
            "end" => {
                let len = self.filtered_options().len();
                if len > 0 {
                    self.open_popup(cx);
                    self.highlighted = len - 1;
                }
            }
            "pageup" => {
                if !self.filtered_options().is_empty() {
                    self.open_popup(cx);
                    self.highlighted = self.highlighted.saturating_sub(5);
                }
            }
            "pagedown" => {
                let len = self.filtered_options().len();
                if len > 0 {
                    self.open_popup(cx);
                    self.highlighted = (self.highlighted + 5).min(len - 1);
                }
            }
            "up" => {
                if self.filtered_options().is_empty() {
                    return;
                }
                self.open_popup(cx);
                self.highlighted = self.highlighted.saturating_sub(1);
            }
            "enter" => {
                let filtered = self.filtered_options();
                if let Some(option) = filtered.get(self.highlighted).cloned() {
                    self.select_option(option, cx);
                    return;
                }
                self.commit_freeform(cx);
                return;
            }
            key if key.chars().count() == 1 => {
                self.query.push_str(key);
                self.open_popup(cx);
                self.highlighted = 0;
            }
            _ => return,
        }
        cx.notify();
    }

    fn on_mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.closing {
            return;
        }
        let handle = self.focus_handle(cx);
        window.focus(&handle, cx);
        self.update_origin(point(
            ev.position.x,
            ev.position.y + px(cx.theme().components.dropdown_height),
        ));
        self.open_popup(cx);
    }
}

impl Render for Combobox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.observing_theme {
            cx.observe_global::<Theme>(|_, cx| cx.notify()).detach();
            self.observing_theme = true;
        }

        let focus_handle = self.focus_handle(cx);
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let spacing = theme.spacing;
        let typography = theme.typography;
        let radii = theme.radii;
        let components = theme.components;
        let focused = focus_handle.is_focused(window);
        let fg = if self.disabled {
            colors.on_neutral_disabled
        } else if self.query.is_empty() {
            colors.placeholder
        } else {
            colors.on_neutral
        };
        let text = if self.query.is_empty() {
            self.placeholder.clone()
        } else {
            SharedString::from(self.query.clone())
        };

        let trigger_bounds_arc = Arc::clone(&self.trigger_bounds);
        let measure_trigger = canvas(
            move |bounds, _, _| {
                if let Ok(mut slot) = trigger_bounds_arc.lock() {
                    *slot = Some(bounds);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let root = div()
            .id(("combobox", cx.entity_id().as_u64()))
            .debug_selector(|| "combobox-trigger".into())
            .key_context("Combobox")
            .track_focus(&focus_handle)
            .on_key_down(
                cx.listener(|combo: &mut Combobox, ev: &KeyDownEvent, window, cx| {
                    combo.handle_key(ev, window, cx);
                }),
            )
            .on_action(crate::focus::focus_next)
            .on_action(crate::focus::focus_previous)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(spacing.sm))
            .w_full()
            .h(px(components.dropdown_height))
            .px(px(spacing.md))
            .rounded(px(radii.md))
            .bg(if self.disabled {
                colors.neutral_disabled
            } else {
                colors.neutral
            })
            .border_1()
            .border_color(self.border_color(&colors, focused))
            .cursor(if self.disabled {
                CursorStyle::Arrow
            } else {
                CursorStyle::IBeam
            })
            .child(
                div()
                    .flex_1()
                    .text_ramp(&typography.body)
                    .text_color(fg)
                    .child(text),
            )
            .child(
                svg()
                    .path("icons/chevron_down.svg")
                    .size(px(12.0))
                    .text_color(fg),
            )
            .child(measure_trigger);
        let mut root = crate::field::input_semantics(
            root,
            crate::field::InputSemantics {
                role: gpui::accesskit::Role::ComboBox,
                name: &self.a11y_name,
                description: &self.a11y_description,
                value: Some(SharedString::from(self.query.clone())),
                placeholder: Some(self.placeholder.clone()),
            },
        )
        .aria_expanded(self.open && !self.disabled);

        if self.open && !self.disabled {
            let close_listener = cx.listener(|combo: &mut Combobox, _, _, cx| {
                combo.close_popup(cx);
            });
            let popup_min_width = self
                .trigger_bounds
                .lock()
                .ok()
                .and_then(|slot| *slot)
                .map(|bounds| f32::from(bounds.size.width).max(components.dropdown_min_width))
                .unwrap_or(components.dropdown_min_width);
            let filtered = self.filtered_options();
            let is_empty = filtered.is_empty();
            if self.highlighted >= filtered.len().max(1) {
                self.highlighted = 0;
            }
            let mut list = div()
                .id("combobox-list")
                .flex()
                .flex_col()
                .min_w(px(popup_min_width))
                .max_h(px(components.dropdown_max_height))
                .overflow_y_scroll()
                .track_scroll(&self.list_scroll)
                .bg(colors.surface)
                .border_1()
                .border_color(colors.stroke_neutral)
                .rounded(px(radii.md))
                .shadow_md()
                .py(px(spacing.xs))
                .on_mouse_down_out(close_listener);

            if !is_empty {
                self.list_scroll.scroll_to_item(self.highlighted);
            }
            for (idx, option) in filtered.into_iter().enumerate() {
                let value = option.value.clone();
                let label = option.label.clone();
                let highlighted = idx == self.highlighted;
                let row_bg = if highlighted {
                    colors.neutral_selected
                } else {
                    colors.surface
                };
                let mut row = div()
                    .id(("combobox-option", idx as u64))
                    .debug_selector(move || format!("combobox-option-{idx}"))
                    .flex()
                    .items_center()
                    .h(px(components.list_item_height))
                    .px(px(spacing.md))
                    .bg(row_bg)
                    .text_ramp(&typography.body)
                    .text_color(colors.on_neutral);

                if !self.closing {
                    row = row
                        .cursor_pointer()
                        .on_mouse_move(cx.listener(move |combo: &mut Combobox, _, _, cx| {
                            if combo.closing {
                                return;
                            }
                            if combo.highlighted != idx {
                                combo.highlighted = idx;
                                cx.notify();
                            }
                        }))
                        .hover({
                            let hover = colors.neutral_hover;
                            move |s| s.bg(hover)
                        })
                        .on_click(cx.listener(
                            move |combo: &mut Combobox, _: &ClickEvent, _, cx| {
                                if combo.closing {
                                    return;
                                }
                                combo.select_option(
                                    ComboboxOption {
                                        value: value.clone(),
                                        label: label.clone(),
                                    },
                                    cx,
                                );
                            },
                        ));
                }

                list = list.child(row.child(option.label));
            }

            if is_empty {
                list = list.child(
                    div()
                        .h(px(components.list_item_height))
                        .px(px(spacing.md))
                        .flex()
                        .items_center()
                        .text_ramp(&typography.body)
                        .text_color(colors.placeholder)
                        .child("No matches"),
                );
            }

            let exiting = self.closing;
            let motion = theme.motion();
            let motion_id = ("combobox-list-motion", self.motion_epoch);
            let list = fluent_core::popup_motion_surface(motion_id, exiting, motion, list);

            root = root.child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopLeft)
                        .position(self.drop_origin)
                        .snap_to_window_with_margin(px(8.))
                        .child(list),
                )
                .with_priority(fluent_core::layer::DROPDOWN),
            );
        }

        root
    }
}

impl crate::FieldControl for Combobox {
    fn set_field_semantics(
        &mut self,
        name: Option<SharedString>,
        description: Option<SharedString>,
    ) {
        self.a11y_name = name;
        self.a11y_description = description;
    }

    fn set_field_validation(&mut self, state: crate::FieldValidationState) {
        self.field_validation = state;
    }
}

impl Focusable for Combobox {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus_handle
            .clone()
            .unwrap_or_else(|| cx.focus_handle().tab_stop(true))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;
    use std::{cell::Cell, rc::Rc};

    use fluent_test_utils::{init_fluent_test, open_fluent_test_window, FluentInteractionExt as _};
    use gpui::TestAppContext;

    use super::*;

    fn open(
        cx: &mut TestAppContext,
        changes: Rc<Cell<usize>>,
    ) -> (gpui::Entity<Combobox>, &mut gpui::VisualTestContext) {
        open_fluent_test_window(cx, move |_, _| {
            Combobox::new()
                .option("apple", "Apple")
                .option("banana", "Banana")
                .option("pear", "Pear")
                .on_select(move |_, _| changes.set(changes.get() + 1))
        })
    }

    #[gpui::test]
    fn click_and_keyboard_selection_fire_once(cx: &mut TestAppContext) {
        let changes = Rc::new(Cell::new(0));
        let (combobox, cx) = open(cx, changes.clone());
        cx.click_selector("combobox-trigger");
        cx.click_selector("combobox-option-1");
        assert_eq!(
            combobox.read_with(cx, |combo, _| combo.selected_value().cloned()),
            Some("banana".into())
        );
        assert_eq!(changes.get(), 1);

        cx.executor().advance_clock(Duration::from_millis(160));
        cx.update(|window, app| window.draw(app).clear(app));
        combobox.update(cx, |combo, cx| {
            combo.query.clear();
            combo.value = None;
            cx.notify();
        });
        cx.click_selector("combobox-trigger");
        cx.type_keys("down enter");
        assert_eq!(
            combobox.read_with(cx, |combo, _| combo.selected_value().cloned()),
            Some("banana".into())
        );
        assert_eq!(changes.get(), 2);
    }

    #[gpui::test]
    fn keyboard_navigation_scrolls_highlighted_option_into_view(cx: &mut TestAppContext) {
        let (combobox, cx) = open_fluent_test_window(cx, |_, _| {
            (0..40).fold(Combobox::new(), |combo, i| {
                combo.option(format!("v{i}"), format!("Option {i}"))
            })
        });
        cx.click_selector("combobox-trigger");
        cx.type_keys("down down down down down down down down down down down down down down down down down down down down");
        cx.update(|window, app| window.draw(app).clear(app));
        combobox.read_with(cx, |combo, _| {
            assert_eq!(combo.highlighted, 20);
            assert!(
                combo.list_scroll.offset().y < px(0.0),
                "list did not scroll: {:?}",
                combo.list_scroll.offset()
            );
        });
    }

    #[gpui::test]
    fn escape_closes_and_filter_text_narrows_options(cx: &mut TestAppContext) {
        let (combobox, cx) = open(cx, Rc::new(Cell::new(0)));
        cx.click_selector("combobox-trigger");
        cx.type_text("pea");
        combobox.read_with(cx, |combo, _| {
            let labels: Vec<_> = combo
                .filtered_options()
                .into_iter()
                .map(|option| option.label)
                .collect();
            assert_eq!(labels, [SharedString::from("Pear")]);
            assert!(combo.open);
        });
        cx.type_keys("escape");
        assert!(combobox.read_with(cx, |combo, _| combo.closing));
    }

    #[gpui::test]
    fn close_popup_keeps_combobox_mounted_until_exit_duration(cx: &mut TestAppContext) {
        init_fluent_test(cx);

        let combobox = cx.new(|_| Combobox::new().option("one", "One"));
        combobox.update(cx, |combobox, cx| {
            combobox.open_popup(cx);
            combobox.close_popup(cx);
            assert!(combobox.open);
            assert!(combobox.closing);
        });

        cx.executor().advance_clock(Duration::from_millis(159));
        combobox.update(cx, |combobox, _| {
            assert!(combobox.open);
            assert!(combobox.closing);
        });

        cx.executor().advance_clock(Duration::from_millis(1));
        combobox.update(cx, |combobox, _| {
            assert!(!combobox.open);
            assert!(!combobox.closing);
        });
    }

    #[gpui::test]
    fn reopening_combobox_cancels_stale_exit_timer(cx: &mut TestAppContext) {
        init_fluent_test(cx);

        let combobox = cx.new(|_| Combobox::new().option("one", "One"));
        combobox.update(cx, |combobox, cx| {
            combobox.open_popup(cx);
            combobox.close_popup(cx);
            combobox.open_popup(cx);
            assert!(combobox.open);
            assert!(!combobox.closing);
        });

        cx.executor().advance_clock(Duration::from_millis(160));
        combobox.update(cx, |combobox, _| {
            assert!(combobox.open);
            assert!(!combobox.closing);
        });
    }

    fn combobox_row_height(compact: bool, cx: &mut TestAppContext) -> f32 {
        let (_w, cx) = open(cx, Rc::new(Cell::new(0)));
        if compact {
            cx.update(|_, app| {
                let theme = app.global_mut::<fluent_core::Theme>();
                theme.components = theme
                    .components
                    .with_row_density(fluent_core::RowDensity::Compact);
            });
        }
        cx.click_selector("combobox-trigger");
        let b = cx
            .selector_bounds("combobox-option-0")
            .expect("option painted");
        f32::from(b.size.height)
    }

    #[gpui::test]
    fn combobox_rows_are_list_item_height_at_default_density(cx: &mut TestAppContext) {
        assert_eq!(combobox_row_height(false, cx), 32.0);
    }

    #[gpui::test]
    fn combobox_rows_follow_compact_density(cx: &mut TestAppContext) {
        assert_eq!(combobox_row_height(true, cx), 28.0);
    }

    #[gpui::test]
    fn error_flag_switches_border_to_danger(cx: &mut TestAppContext) {
        init_fluent_test(cx);
        let colors = cx.update(|cx| cx.theme().colors.clone());
        let plain = Combobox::new();
        let invalid = Combobox::new().error(true);
        assert_eq!(plain.border_color(&colors, false), colors.stroke_neutral);
        assert_eq!(invalid.border_color(&colors, false), colors.status_error);
        assert_eq!(invalid.border_color(&colors, true), colors.status_error);
        assert_ne!(plain.border_color(&colors, true), colors.status_error);
    }
}
