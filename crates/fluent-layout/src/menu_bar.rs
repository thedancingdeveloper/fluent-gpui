use fluent_core::TextRampExt;
use std::sync::{Arc, Mutex};

use fluent_core::{LayoutDirection, Theme, ThemeProvider as _};
use gpui::{
    anchored, canvas, deferred, div, point, prelude::*, px, svg, Anchor, App, Bounds, ClickEvent,
    Context, FocusHandle, IntoElement, KeyDownEvent, MouseButton, Pixels, Render, Role,
    SharedString, Subscription, WeakEntity, WeakFocusHandle, Window, WindowId,
};

use crate::context_menu::ContextMenuItem;
use crate::menu_tree::{self, MenuRenderEnv};

#[derive(Clone)]
/// Public API item.
pub struct MenuDef {
    /// Public API item.
    pub label: SharedString,
    /// Public API item.
    pub items: Vec<ContextMenuItem>,
}

/// Builder facade for menu bar items.
///
/// `MenuBar` uses `ContextMenuItem` as its canonical item model so app menus,
/// context menus, and cascades share the same semantics.
pub struct MenuItemDef;

impl MenuItemDef {
    /// Public API item.
    pub fn action(
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> ContextMenuItem {
        ContextMenuItem::action(label, on_click)
    }

    /// Public API item.
    pub fn action_with_shortcut(
        label: impl Into<SharedString>,
        shortcut: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> ContextMenuItem {
        ContextMenuItem::action(label, on_click).shortcut(shortcut)
    }

    /// Public API item.
    pub fn action_with_icon(
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> ContextMenuItem {
        ContextMenuItem::action_with_icon(label, icon, on_click)
    }

    /// Public API item.
    pub fn checkbox(
        label: impl Into<SharedString>,
        checked: bool,
        on_click: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> ContextMenuItem {
        ContextMenuItem::checkbox(label, checked, on_click)
    }

    /// Public API item.
    pub fn radio(
        label: impl Into<SharedString>,
        selected: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> ContextMenuItem {
        ContextMenuItem::radio(label, selected, on_click)
    }

    /// Public API item.
    pub fn submenu(label: impl Into<SharedString>, items: Vec<ContextMenuItem>) -> ContextMenuItem {
        ContextMenuItem::submenu(label, items)
    }

    /// Public API item.
    pub fn separator() -> ContextMenuItem {
        ContextMenuItem::Separator
    }
}

/// A horizontal application menu bar (File | Edit | View | ...).
///
/// Top-level menus render attached dropdowns. Items use the same model as
/// `ContextMenu`, including actions, checkbox/radio state, disabled rows,
/// separators, and cascaded submenus.
pub struct MenuBar {
    /// Public API item.
    pub menus: Vec<MenuDef>,
    /// Public API item.
    pub open_index: Option<usize>,
    closing: bool,
    motion_epoch: u64,
    active_index: usize,
    selected_path: Vec<usize>,
    open_path: Vec<usize>,
    hover_intent: menu_tree::HoverIntent,
    focus_handle: FocusHandle,
    trigger_bounds: Vec<Arc<Mutex<Option<Bounds<Pixels>>>>>,
    window_id: Option<WindowId>,
    prior_focus: Option<WeakFocusHandle>,
    aria_label: Option<SharedString>,
    _key_subscriptions: Vec<Subscription>,
}

impl MenuBar {
    /// Public API item.
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.observe_global::<Theme>(|_, cx| cx.notify()).detach();

        // Window-wide keys: F10 and Alt+<access key> (intercepted so they work
        // wherever focus is), and a lone Alt tap (observed on release).
        let weak = cx.entity().downgrade();
        let intercept = cx.intercept_keystrokes({
            move |ev, window, cx| {
                let consumed = weak
                    .update(cx, |bar, cx| bar.global_key(&ev.keystroke, window, cx))
                    .unwrap_or(false);
                if consumed {
                    cx.stop_propagation();
                }
            }
        });
        let observe = cx.observe_keystrokes(|bar, ev, window, cx| {
            if ev.keystroke.key == "alt"
                && bar.in_window(window)
                && !bar.focus_handle.is_focused(window)
            {
                bar.activate(window, cx);
            }
        });

        Self {
            menus: vec![],
            open_index: None,
            closing: false,
            motion_epoch: 0,
            active_index: 0,
            selected_path: Vec::new(),
            open_path: Vec::new(),
            hover_intent: menu_tree::HoverIntent::default(),
            focus_handle: cx.focus_handle().tab_stop(true),
            trigger_bounds: Vec::new(),
            window_id: None,
            prior_focus: None,
            aria_label: None,
            _key_subscriptions: vec![intercept, observe],
        }
    }

    /// Whether top-level trigger `idx` shows the active background: its menu
    /// is open, or it is the keyboard-active trigger while the bar is engaged.
    fn trigger_highlighted(&self, idx: usize, window: &Window) -> bool {
        let engaged = self.open_index.is_some() || self.focus_handle.is_focused(window);
        let active = self.active_index.min(self.menus.len().saturating_sub(1));
        self.open_index == Some(idx) || (engaged && active == idx)
    }

    fn in_window(&self, window: &Window) -> bool {
        self.window_id == Some(window.window_handle().window_id())
    }

    /// Moves focus to the menu bar, highlighting the first menu, as F10 or a
    /// tap of Alt does. Escape returns focus to where it was.
    pub fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menus.is_empty() {
            return;
        }
        if !self.focus_handle.is_focused(window) {
            self.prior_focus = window.focused(cx).map(|h| h.downgrade());
            window.focus(&self.focus_handle, cx);
        }
        if self.open_index.is_none() {
            self.active_index = 0;
        }
        cx.notify();
    }

    /// F10 and Alt+<access key>, from anywhere in the window. Returns whether
    /// the keystroke was consumed.
    fn global_key(
        &mut self,
        keystroke: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.in_window(window) || self.menus.is_empty() || self.closing {
            return false;
        }
        let m = &keystroke.modifiers;
        if keystroke.key == "f10" && !m.shift && !m.alt && !m.control && !m.platform {
            if self.focus_handle.is_focused(window) {
                self.dismiss(window, cx);
            } else {
                self.activate(window, cx);
            }
            return true;
        }
        if m.alt && !self.focus_handle.is_focused(window) {
            if let Some(idx) = self.top_level_for_key(keystroke) {
                self.activate(window, cx);
                self.open_menu(idx, false);
                cx.notify();
                return true;
            }
        }
        false
    }

    fn top_level_for_key(&self, keystroke: &gpui::Keystroke) -> Option<usize> {
        let ch = menu_tree::typed_access_char(keystroke)?
            .to_lowercase()
            .next()?;
        let start = self.active_index + 1;
        (0..self.menus.len())
            .map(|offset| (start + offset) % self.menus.len())
            .find(|&idx| menu_tree::access_key(&self.menus[idx].label) == Some(ch))
    }

    /// Closes any open menu and hands focus back to where it came from.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close(cx);
        match self.prior_focus.take().and_then(|h| h.upgrade()) {
            Some(prior) => window.focus(&prior, cx),
            None => window.blur(cx),
        }
    }

    /// Public API item.
    pub fn menu(mut self, label: impl Into<SharedString>, items: Vec<ContextMenuItem>) -> Self {
        self.menus.push(MenuDef {
            label: label.into(),
            items,
        });
        self.trigger_bounds.push(Arc::new(Mutex::new(None)));
        self
    }

    /// Sets the accessible name announced by assistive technology.
    /// Defaults to `"Menu bar"`.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub(crate) fn ensure_front_menu(
        &mut self,
        label: impl Into<SharedString>,
        items: Vec<ContextMenuItem>,
    ) {
        let label = label.into();
        // Compare without the `&` mnemonic marker so an app's own "&File" counts
        // as the File menu (WI-4835); it keeps its items and gets no duplicate.
        let plain = |l: &str| l.replace('&', "");
        let wanted = plain(&label);
        if self.menus.iter().any(|menu| plain(&menu.label) == wanted) {
            return;
        }

        self.menus.insert(0, MenuDef { label, items });
        self.trigger_bounds.insert(0, Arc::new(Mutex::new(None)));

        if let Some(open_index) = &mut self.open_index {
            *open_index += 1;
            self.active_index += 1;
        } else {
            self.active_index = 0;
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        if self.open_index.is_none() || self.closing {
            return;
        }

        let duration = cx.theme().motion().popup_exit_duration();
        if duration.is_zero() || cx.reduce_motion() {
            self.open_index = None;
            self.closing = false;
            self.motion_epoch = self.motion_epoch.wrapping_add(1);
            self.selected_path.clear();
            self.open_path.clear();
            cx.notify();
            return;
        }

        self.closing = true;
        self.motion_epoch = self.motion_epoch.wrapping_add(1);
        let epoch = self.motion_epoch;

        cx.spawn(
            move |bar: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    cx.background_executor().timer(duration).await;
                    bar.update(&mut cx, move |bar, cx| {
                        if bar.motion_epoch == epoch && bar.closing {
                            bar.open_index = None;
                            bar.closing = false;
                            bar.selected_path.clear();
                            bar.open_path.clear();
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

    fn current_items(&self) -> Option<&[ContextMenuItem]> {
        if self.closing {
            return None;
        }
        let idx = self.open_index?;
        Some(&self.menus.get(idx)?.items)
    }

    fn open_menu(&mut self, idx: usize, select_last: bool) {
        if self.menus.is_empty() {
            return;
        }
        let idx = idx.min(self.menus.len() - 1);
        self.active_index = idx;
        self.closing = false;
        self.motion_epoch = self.motion_epoch.wrapping_add(1);
        self.open_index = Some(idx);
        self.open_path.clear();
        self.selected_path = if select_last {
            menu_tree::last_enabled_path(&self.menus[idx].items, &[]).unwrap_or_default()
        } else {
            menu_tree::first_enabled_path(&self.menus[idx].items, &[]).unwrap_or_default()
        };
    }

    fn move_top_menu(&mut self, delta: isize) {
        if self.menus.is_empty() {
            return;
        }
        let len = self.menus.len();
        let next = if delta < 0 {
            if self.active_index == 0 {
                len - 1
            } else {
                self.active_index - 1
            }
        } else {
            (self.active_index + 1) % len
        };
        if self.open_index.is_some() && !self.closing {
            self.open_menu(next, false);
        } else {
            self.active_index = next;
        }
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        let Some(open_idx) = self.open_index else {
            return;
        };
        let Some(menu) = self.menus.get(open_idx) else {
            return;
        };
        if menu_tree::move_selection(&menu.items, &mut self.selected_path, delta) {
            self.open_path = menu_tree::parent_path(&self.selected_path);
            cx.notify();
        }
    }

    fn enter_submenu(&mut self, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        let Some(open_idx) = self.open_index else {
            return;
        };
        let Some(menu) = self.menus.get(open_idx) else {
            return;
        };
        if menu_tree::enter_submenu(&menu.items, &mut self.selected_path, &mut self.open_path) {
            cx.notify();
        }
    }

    fn leave_submenu(&mut self, cx: &mut Context<Self>) {
        menu_tree::leave_submenu(&mut self.selected_path, &mut self.open_path);
        cx.notify();
    }

    fn invoke_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(items) = self.current_items() else {
            return;
        };
        let Some(item) = menu_tree::enabled_item_at_path(items, &self.selected_path).cloned()
        else {
            return;
        };

        match item {
            ContextMenuItem::Action {
                disabled, on_click, ..
            } if !disabled => {
                let ev = ClickEvent::default();
                on_click(&ev, window, cx);
                self.close(cx);
            }
            ContextMenuItem::Checkbox {
                checked,
                disabled,
                on_click,
                ..
            } if !disabled => {
                let ev = ClickEvent::default();
                on_click(!checked, &ev, window, cx);
                self.close(cx);
            }
            ContextMenuItem::Radio {
                disabled, on_click, ..
            } if !disabled => {
                let ev = ClickEvent::default();
                on_click(&ev, window, cx);
                self.close(cx);
            }
            ContextMenuItem::Submenu { disabled, .. } if !disabled => self.enter_submenu(cx),
            _ => {}
        }
    }

    fn handle_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }

        match ev.keystroke.key.as_str() {
            "escape" => {
                if self.open_index.is_some() {
                    self.close(cx);
                } else {
                    self.dismiss(window, cx);
                }
            }
            "f10" if !ev.keystroke.modifiers.shift => self.dismiss(window, cx),
            "left" if !self.is_rtl(cx) => {
                if self.selected_path.len() > 1 {
                    self.leave_submenu(cx);
                } else {
                    self.move_top_menu(-1);
                    cx.notify();
                }
            }
            "right" if !self.is_rtl(cx) => {
                let submenu_selected = self
                    .current_items()
                    .and_then(|items| menu_tree::item_at_path(items, &self.selected_path))
                    .is_some_and(|item| matches!(item, ContextMenuItem::Submenu { .. }));
                if submenu_selected {
                    self.enter_submenu(cx);
                } else {
                    self.move_top_menu(1);
                    cx.notify();
                }
            }
            "down" => {
                if self.open_index.is_none() {
                    self.open_menu(self.active_index, false);
                    cx.notify();
                } else {
                    self.move_selection(1, cx);
                }
            }
            "up" => {
                if self.open_index.is_none() {
                    self.open_menu(self.active_index, true);
                    cx.notify();
                } else {
                    self.move_selection(-1, cx);
                }
            }
            "enter" | "space" => {
                if self.open_index.is_some() {
                    self.invoke_selected(window, cx);
                } else {
                    self.open_menu(self.active_index, false);
                    cx.notify();
                }
            }
            _ => {
                if matches!(ev.keystroke.key.as_str(), "left" | "right") {
                    if ev.keystroke.key == "left" {
                        self.enter_or_move_right(cx);
                    } else {
                        self.leave_or_move_left(cx);
                    }
                    return;
                }
                if let Some(ch) = menu_tree::typed_access_char(&ev.keystroke) {
                    self.press_access_key(ch, &ev.keystroke, window, cx);
                }
            }
        }
    }

    fn is_rtl(&self, cx: &Context<Self>) -> bool {
        LayoutDirection::current(cx).is_rtl()
    }

    fn enter_or_move_right(&mut self, cx: &mut Context<Self>) {
        let submenu_selected = self
            .current_items()
            .and_then(|items| menu_tree::item_at_path(items, &self.selected_path))
            .is_some_and(|item| matches!(item, ContextMenuItem::Submenu { .. }));
        if submenu_selected {
            self.enter_submenu(cx);
        } else {
            self.move_top_menu(1);
            cx.notify();
        }
    }

    fn leave_or_move_left(&mut self, cx: &mut Context<Self>) {
        if self.selected_path.len() > 1 {
            self.leave_submenu(cx);
        } else {
            self.move_top_menu(-1);
            cx.notify();
        }
    }

    /// An access key typed while the bar has focus: with a menu open (and no
    /// Alt) it picks an item at the open level, otherwise it opens a menu.
    fn press_access_key(
        &mut self,
        ch: char,
        keystroke: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !keystroke.modifiers.alt && !self.closing {
            if let Some(open_idx) = self.open_index {
                let parent = menu_tree::parent_path(&self.selected_path);
                let current = self.selected_path.last().copied();
                let found = self
                    .menus
                    .get(open_idx)
                    .and_then(|menu| menu_tree::find_access_key(&menu.items, &parent, ch, current));
                if let Some(path) = found {
                    self.selected_path = path;
                    self.open_path = parent;
                    self.invoke_selected(window, cx);
                    cx.notify();
                }
                return;
            }
        }
        if let Some(idx) = self.top_level_for_key(keystroke) {
            self.open_menu(idx, false);
            cx.notify();
        }
    }

    fn render_items(
        &self,
        items: &[ContextMenuItem],
        path_prefix: Vec<usize>,
        self_weak: WeakEntity<Self>,
        env: &MenuRenderEnv,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let mut menu = div()
            .id(SharedString::from(format!(
                "{}-panel-{:?}",
                "menubar", path_prefix
            )))
            .role(Role::Menu)
            .relative()
            .flex()
            .flex_col()
            .bg(env.colors.surface)
            .border_1()
            .border_color(env.colors.stroke_neutral)
            .rounded(px(env.radii.md))
            .py(px(env.spacing.xs))
            .min_w(px(env.components.menu_min_width))
            .max_w(px(env.components.menu_max_width))
            .shadow_md();

        for (idx, item) in items.iter().enumerate() {
            let mut path = path_prefix.clone();
            path.push(idx);
            let selected = self.selected_path == path;

            match item {
                ContextMenuItem::Action {
                    label,
                    shortcut,
                    icon,
                    disabled,
                    on_click,
                } => {
                    let cb = on_click.clone();
                    let closer = self_weak.clone();
                    let hover_parent = menu_tree::parent_path(&path);
                    let select_path = path.clone();
                    let fg = if *disabled {
                        env.colors.on_neutral_disabled
                    } else {
                        env.colors.on_neutral
                    };
                    let mut row = menu_tree::row_base(
                        "menu-item",
                        &path,
                        selected,
                        fg,
                        env,
                        Role::MenuItem,
                        label,
                    )
                    .on_mouse_move(cx.listener(
                        move |bar: &mut MenuBar, _, _, cx| {
                            menu_tree::hover_row(
                                bar,
                                select_path.clone(),
                                hover_parent.clone(),
                                cx,
                            );
                        },
                    ));
                    if !disabled && !self.closing {
                        row = row
                            .cursor_pointer()
                            .hover({
                                let hover = env.colors.subtle_hover;
                                move |s| s.bg(hover)
                            })
                            .active({
                                let pressed = env.colors.subtle_selected;
                                move |s| s.bg(pressed)
                            })
                            .on_mouse_down(MouseButton::Left, move |_, win, cx| {
                                if closer.update(cx, |bar, _| bar.closing).unwrap_or(true) {
                                    return;
                                }
                                cx.stop_propagation();
                                let ev = ClickEvent::default();
                                cb(&ev, win, cx);
                                closer.update(cx, |bar, cx| bar.close(cx)).ok();
                            });
                    }
                    row = row
                        .child(menu_tree::icon_slot(icon.clone(), fg, env))
                        .child(
                            div()
                                .debug_selector({
                                    let selector = format!("menu-label-{label}");
                                    move || selector
                                })
                                .flex_auto()
                                .min_w_0()
                                .overflow_hidden()
                                .child(menu_tree::label_element(label, true)),
                        );
                    if let Some(shortcut) = shortcut.clone() {
                        row = row.child(menu_tree::shortcut_column(shortcut, env));
                    }
                    menu = menu.child(row);
                }
                ContextMenuItem::Checkbox {
                    label,
                    checked,
                    shortcut,
                    disabled,
                    on_click,
                } => {
                    let cb = on_click.clone();
                    let closer = self_weak.clone();
                    let hover_parent = menu_tree::parent_path(&path);
                    let select_path = path.clone();
                    let next = !checked;
                    let fg = if *disabled {
                        env.colors.on_neutral_disabled
                    } else {
                        env.colors.on_neutral
                    };
                    let mut row = menu_tree::row_base(
                        "menu-item",
                        &path,
                        selected,
                        fg,
                        env,
                        Role::MenuItemCheckBox,
                        label,
                    )
                    .on_mouse_move(cx.listener(
                        move |bar: &mut MenuBar, _, _, cx| {
                            menu_tree::hover_row(
                                bar,
                                select_path.clone(),
                                hover_parent.clone(),
                                cx,
                            );
                        },
                    ));
                    if !disabled && !self.closing {
                        row = row
                            .cursor_pointer()
                            .hover({
                                let hover = env.colors.subtle_hover;
                                move |s| s.bg(hover)
                            })
                            .active({
                                let pressed = env.colors.subtle_selected;
                                move |s| s.bg(pressed)
                            })
                            .on_mouse_down(MouseButton::Left, move |_, win, cx| {
                                if closer.update(cx, |bar, _| bar.closing).unwrap_or(true) {
                                    return;
                                }
                                cx.stop_propagation();
                                let ev = ClickEvent::default();
                                cb(next, &ev, win, cx);
                                closer.update(cx, |bar, cx| bar.close(cx)).ok();
                            });
                    }
                    let check = if *checked {
                        svg()
                            .path("icons/checkmark.svg")
                            .size(px(env.components.popup_icon_slot))
                            .text_color(fg)
                            .into_any_element()
                    } else {
                        div()
                            .size(px(env.components.popup_icon_slot))
                            .into_any_element()
                    };
                    row = row
                        .child(
                            div()
                                .flex_none()
                                .size(px(env.components.popup_icon_slot))
                                .child(check),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .child(menu_tree::label_element(label, true)),
                        );
                    if let Some(shortcut) = shortcut.clone() {
                        row = row.child(menu_tree::shortcut_column(shortcut, env));
                    }
                    menu = menu.child(row);
                }
                ContextMenuItem::Radio {
                    label,
                    selected: checked,
                    shortcut,
                    disabled,
                    on_click,
                } => {
                    let cb = on_click.clone();
                    let closer = self_weak.clone();
                    let hover_parent = menu_tree::parent_path(&path);
                    let select_path = path.clone();
                    let fg = if *disabled {
                        env.colors.on_neutral_disabled
                    } else {
                        env.colors.on_neutral
                    };
                    let mut row = menu_tree::row_base(
                        "menu-item",
                        &path,
                        selected,
                        fg,
                        env,
                        Role::MenuItemRadio,
                        label,
                    )
                    .on_mouse_move(cx.listener(
                        move |bar: &mut MenuBar, _, _, cx| {
                            menu_tree::hover_row(
                                bar,
                                select_path.clone(),
                                hover_parent.clone(),
                                cx,
                            );
                        },
                    ));
                    if !disabled && !self.closing {
                        row = row
                            .cursor_pointer()
                            .hover({
                                let hover = env.colors.subtle_hover;
                                move |s| s.bg(hover)
                            })
                            .active({
                                let pressed = env.colors.subtle_selected;
                                move |s| s.bg(pressed)
                            })
                            .on_mouse_down(MouseButton::Left, move |_, win, cx| {
                                if closer.update(cx, |bar, _| bar.closing).unwrap_or(true) {
                                    return;
                                }
                                cx.stop_propagation();
                                let ev = ClickEvent::default();
                                cb(&ev, win, cx);
                                closer.update(cx, |bar, cx| bar.close(cx)).ok();
                            });
                    }
                    row = row
                        .child(
                            div()
                                .flex_none()
                                .size(px(env.components.popup_icon_slot))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .size(px(if *checked { 6.0 } else { 0.0 }))
                                        .rounded(px(env.radii.pill))
                                        .bg(fg),
                                ),
                        )
                        .child(
                            div()
                                .flex_auto()
                                .min_w_0()
                                .overflow_hidden()
                                .child(menu_tree::label_element(label, true)),
                        );
                    if let Some(shortcut) = shortcut.clone() {
                        row = row.child(menu_tree::shortcut_column(shortcut, env));
                    }
                    menu = menu.child(row);
                }
                ContextMenuItem::Submenu {
                    label,
                    icon,
                    disabled,
                    items,
                } => {
                    let select_path = path.clone();
                    let fg = if *disabled {
                        env.colors.on_neutral_disabled
                    } else {
                        env.colors.on_neutral
                    };
                    let mut row = menu_tree::row_base(
                        "menu-item",
                        &path,
                        selected,
                        fg,
                        env,
                        Role::MenuItem,
                        label,
                    );
                    if !disabled && !self.closing {
                        row = row
                            .cursor_pointer()
                            .hover({
                                let hover = env.colors.subtle_hover;
                                move |s| s.bg(hover)
                            })
                            .active({
                                let pressed = env.colors.subtle_selected;
                                move |s| s.bg(pressed)
                            })
                            .on_mouse_move(cx.listener(move |bar: &mut MenuBar, _, _, cx| {
                                menu_tree::hover_row(
                                    bar,
                                    select_path.clone(),
                                    select_path.clone(),
                                    cx,
                                );
                            }));
                    }
                    row = row
                        .child(menu_tree::icon_slot(icon.clone(), fg, env))
                        .child(
                            div()
                                .flex_auto()
                                .min_w_0()
                                .overflow_hidden()
                                .child(menu_tree::label_element(label, true)),
                        )
                        .child(menu_tree::submenu_chevron(fg, env));
                    if !disabled && menu_tree::path_starts_with(&self.open_path, &path) {
                        let submenu =
                            self.render_items(items, path.clone(), self_weak.clone(), env, cx);
                        row = row.child(menu_tree::submenu_flyout(
                            submenu,
                            env,
                            fluent_core::layer::SUBMENU + path.len(),
                        ));
                    }
                    menu = menu.child(row);
                }
                ContextMenuItem::Separator => {
                    menu = menu.child(menu_tree::separator(env));
                }
            }
        }

        menu.into_any_element()
    }
}

impl menu_tree::HoverMenu for MenuBar {
    fn is_closing(&self) -> bool {
        self.closing
    }

    fn hover_intent(&mut self) -> &mut menu_tree::HoverIntent {
        &mut self.hover_intent
    }

    fn paths_mut(&mut self) -> (&mut Vec<usize>, &mut Vec<usize>) {
        (&mut self.selected_path, &mut self.open_path)
    }
}

impl Render for MenuBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let spacing = theme.spacing;
        let typography = theme.typography;
        let radii = theme.radii;
        let components = theme.components;
        let motion = theme.motion();
        let bar_height = components.chrome_height;
        let env =
            MenuRenderEnv::from_theme(theme, fluent_core::LayoutDirection::current(cx).is_rtl());
        let rtl = LayoutDirection::current(cx).is_rtl();

        let self_weak = cx.entity().downgrade();
        let open_idx = self.open_index;
        self.window_id = Some(window.window_handle().window_id());
        let show_access_keys = open_idx.is_some() || self.focus_handle.is_focused(window);

        let bar_bg = colors.surface_dim;
        let trigger_hover_bg = colors.subtle_hover;
        let trigger_pressed_bg = colors.subtle_selected;
        let trigger_active_bg = colors.neutral;
        let trigger_text = colors.on_neutral;

        // Build the trigger buttons row.
        let mut triggers_row = div()
            .flex()
            .when(rtl, |row| row.flex_row_reverse())
            .when(!rtl, |row| row.flex_row())
            .items_center()
            .debug_selector(|| "menu-bar".into())
            .h(px(bar_height))
            .bg(bar_bg)
            .px(px(spacing.sm));

        for (idx, menu_def) in self.menus.iter().enumerate() {
            let label = menu_def.label.clone();
            let is_open = open_idx == Some(idx);
            let sw_click = self_weak.clone();
            let trigger_bg = if self.trigger_highlighted(idx, window) {
                trigger_active_bg
            } else {
                bar_bg
            };
            let focus_handle = self.focus_handle.clone();

            // 0×0 absolute overlay on the trigger — prepaint captures window-coordinate bounds.
            let bounds_arc = self.trigger_bounds.get(idx).cloned().unwrap_or_default();
            let tracker = canvas(
                move |bounds, _, _| {
                    if let Ok(mut slot) = bounds_arc.lock() {
                        *slot = Some(bounds);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0();

            let trigger = div()
                .id(SharedString::from(format!("menu-trigger-{idx}")))
                .role(Role::MenuItem)
                .aria_label(menu_tree::accessible_label(&label))
                .aria_expanded(is_open)
                .relative()
                .flex()
                .items_center()
                .px(px(spacing.md))
                .h_full()
                .text_ramp(&typography.body)
                .text_color(trigger_text)
                .bg(trigger_bg)
                .rounded(px(radii.sm))
                .cursor_pointer()
                .hover(move |s| {
                    if open_idx != Some(idx) {
                        s.bg(trigger_hover_bg)
                    } else {
                        s
                    }
                })
                .active(move |s| {
                    if open_idx != Some(idx) {
                        s.bg(trigger_pressed_bg)
                    } else {
                        s
                    }
                })
                .on_mouse_down(MouseButton::Left, move |_, win, cx| {
                    win.focus(&focus_handle, cx);
                    sw_click
                        .update(cx, |bar, cx| {
                            if bar.open_index == Some(idx) && !bar.closing {
                                bar.close(cx);
                            } else if bar.open_index != Some(idx) {
                                bar.open_menu(idx, false);
                                cx.notify();
                            }
                        })
                        .ok();
                })
                .child(menu_tree::label_element(&label, show_access_keys))
                .child(tracker);

            triggers_row = triggers_row.child(trigger);
        }

        // Build the dropdown overlay for the currently open menu (if any).
        // Rendered via deferred + anchored so it paints above all other content at the
        // correct window-coordinate position regardless of the menu bar's depth in the tree.
        let overlay = if let Some(oi) = self.open_index {
            let anchor = self
                .trigger_bounds
                .get(oi)
                .and_then(|arc| arc.lock().ok())
                .and_then(|g| *g)
                .map(|b: Bounds<Pixels>| point(b.origin.x, b.origin.y + b.size.height))
                .unwrap_or_else(|| point(px(0.0), px(bar_height)));

            let items = self
                .menus
                .get(oi)
                .map(|m| m.items.clone())
                .unwrap_or_default();
            let item_list = self.render_items(&items, Vec::new(), self_weak.clone(), &env, cx);
            let item_list = fluent_core::popup_motion_surface(
                ("menu-bar-popup-motion", self.motion_epoch),
                self.closing,
                motion,
                item_list,
            );

            let mut popup = div();
            if !self.closing {
                let closer = self_weak.clone();
                popup = popup.child(menu_tree::window_backdrop(
                    "menu-backdrop",
                    window,
                    move |_, cx| {
                        closer.update(cx, |bar, cx| bar.close(cx)).ok();
                    },
                ));
            }
            Some(
                deferred(
                    popup.child(
                        anchored()
                            .anchor(Anchor::TopLeft)
                            .position(anchor)
                            .snap_to_window_with_margin(px(menu_tree::SUBMENU_WINDOW_MARGIN))
                            .child(item_list),
                    ),
                )
                .with_priority(fluent_core::layer::MENU),
            )
        } else {
            None
        };

        // Root wrapper. No .relative() here — adding it would make this div the CSS containing
        // block for the absolutely-positioned deferred overlay, constraining the backdrop to
        // bar_height px instead of the full window. Without it, absolute().inset_0() in the
        // deferred overlay stretches to the viewport, giving the backdrop full-window coverage.
        let mut root = div()
            .id("menu-bar")
            .role(Role::MenuBar)
            .aria_label(
                self.aria_label
                    .clone()
                    .unwrap_or_else(|| SharedString::from("Menu bar")),
            )
            .key_context("MenuBar")
            .track_focus(&self.focus_handle)
            .on_key_down(
                cx.listener(|bar: &mut MenuBar, ev: &KeyDownEvent, window, cx| {
                    bar.handle_key(ev, window, cx);
                }),
            )
            .flex()
            .flex_col()
            .h(px(bar_height));

        root = root.child(triggers_row);
        if let Some(ov) = overlay {
            root = root.child(ov);
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use fluent_test_utils::{init_fluent_test, open_fluent_test_window, FluentInteractionExt as _};
    use gpui::{Entity, TestAppContext};

    use super::*;

    #[gpui::test]
    fn close_keeps_menu_bar_paths_until_exit_duration(cx: &mut TestAppContext) {
        init_fluent_test(cx);

        let bar = cx.new(|cx| {
            MenuBar::new(cx).menu(
                "File",
                vec![ContextMenuItem::submenu(
                    "More",
                    vec![ContextMenuItem::action("Open", |_, _, _| {})],
                )],
            )
        });

        bar.update(cx, |bar, cx| {
            bar.open_menu(0, false);
            bar.enter_submenu(cx);
            assert_eq!(bar.open_path, vec![0]);
            assert_eq!(bar.selected_path, vec![0, 0]);

            bar.close(cx);
            assert_eq!(bar.open_index, Some(0));
            assert!(bar.closing);
            assert_eq!(bar.open_path, vec![0]);
            assert_eq!(bar.selected_path, vec![0, 0]);
        });

        cx.executor().advance_clock(Duration::from_millis(159));
        bar.update(cx, |bar, _| {
            assert_eq!(bar.open_index, Some(0));
            assert!(bar.closing);
            assert_eq!(bar.open_path, vec![0]);
            assert_eq!(bar.selected_path, vec![0, 0]);
        });

        cx.executor().advance_clock(Duration::from_millis(1));
        bar.update(cx, |bar, _| {
            assert_eq!(bar.open_index, None);
            assert!(!bar.closing);
            assert!(bar.open_path.is_empty());
            assert!(bar.selected_path.is_empty());
        });
    }

    #[gpui::test]
    fn ensure_front_menu_keeps_trigger_bounds_aligned(cx: &mut TestAppContext) {
        init_fluent_test(cx);

        let bar = cx.new(|cx| {
            MenuBar::new(cx)
                .menu("Edit", vec![ContextMenuItem::action("Undo", |_, _, _| {})])
                .menu("View", vec![ContextMenuItem::action("Zoom", |_, _, _| {})])
        });

        bar.update(cx, |bar, _| {
            bar.ensure_front_menu("File", vec![ContextMenuItem::action("Exit", |_, _, _| {})]);

            assert_eq!(bar.menus.len(), 3);
            assert_eq!(bar.trigger_bounds.len(), 3);
            assert_eq!(bar.menus[0].label.as_ref(), "File");
            assert_eq!(bar.menus[1].label.as_ref(), "Edit");
            assert_eq!(bar.menus[2].label.as_ref(), "View");
            assert_eq!(bar.active_index, 0);
        });
    }

    #[gpui::test]
    fn ensure_front_menu_treats_mnemonic_label_as_existing(cx: &mut TestAppContext) {
        init_fluent_test(cx);
        let bar = cx.new(|cx| {
            MenuBar::new(cx)
                .menu("&File", vec![ContextMenuItem::action("New", |_, _, _| {})])
                .menu("&Edit", vec![ContextMenuItem::action("Cut", |_, _, _| {})])
        });
        bar.update(cx, |bar, _| {
            bar.ensure_front_menu("File", vec![ContextMenuItem::action("Exit", |_, _, _| {})]);
            assert_eq!(bar.menus.len(), 2);
            assert_eq!(bar.trigger_bounds.len(), 2);
            assert_eq!(bar.menus[0].label.as_ref(), "&File");
            assert_eq!(bar.menus[0].items.len(), 1);
        });
    }

    #[gpui::test]
    fn ensure_front_menu_is_idempotent(cx: &mut TestAppContext) {
        init_fluent_test(cx);

        let bar = cx.new(|cx| {
            MenuBar::new(cx).menu("File", vec![ContextMenuItem::action("Open", |_, _, _| {})])
        });

        bar.update(cx, |bar, _| {
            bar.ensure_front_menu("File", vec![ContextMenuItem::action("Exit", |_, _, _| {})]);

            assert_eq!(bar.menus.len(), 1);
            assert_eq!(bar.trigger_bounds.len(), 1);
            assert_eq!(bar.menus[0].items.len(), 1);
        });
    }

    #[gpui::test]
    fn accessibility_snapshot_reports_menubar_menu_and_items(cx: &mut TestAppContext) {
        use fluent_test_utils::{open_fluent_test_window, FluentInteractionExt as _};
        let (bar, vcx) = open_fluent_test_window(cx, |_, cx| {
            MenuBar::new(cx).menu(
                "File",
                vec![
                    ContextMenuItem::action("Open", |_, _, _| {}),
                    ContextMenuItem::checkbox("Wrap", true, |_, _, _, _| {}),
                ],
            )
        });
        assert_eq!(
            vcx.accessibility_snapshot(),
            vec![
                "Window".to_string(),
                "MenuBar \"Menu bar\"".to_string(),
                "MenuItem \"File\" [expanded=false]".to_string(),
            ]
        );
        bar.update(vcx, |bar, cx| {
            bar.open_menu(0, false);
            cx.notify();
        });
        assert_eq!(
            vcx.accessibility_snapshot(),
            vec![
                "Window".to_string(),
                "MenuBar \"Menu bar\"".to_string(),
                "MenuItem \"File\" [expanded=true]".to_string(),
                "Menu".to_string(),
                "MenuItem \"Open\"".to_string(),
                "MenuItemCheckBox \"Wrap\"".to_string(),
            ]
        );
    }

    #[gpui::test]
    fn resting_bar_has_no_stuck_active_trigger(cx: &mut TestAppContext) {
        let hits = Default::default();
        let (bar, cx) = keyboard_bar(cx, hits);
        bar.update_in(cx, |bar, window, _| {
            assert!(!bar.trigger_highlighted(0, window));
            assert!(!bar.trigger_highlighted(1, window));
        });
        bar.update_in(cx, |bar, window, cx| {
            bar.activate(window, cx);
            assert!(bar.trigger_highlighted(0, window));
            assert!(!bar.trigger_highlighted(1, window));
        });
        bar.update_in(cx, |bar, window, cx| {
            bar.dismiss(window, cx);
            bar.open_menu(1, false);
            assert!(bar.trigger_highlighted(1, window));
        });
    }

    fn keyboard_bar<'a>(
        cx: &'a mut TestAppContext,
        hits: std::rc::Rc<std::cell::RefCell<Vec<&'static str>>>,
    ) -> (Entity<MenuBar>, &'a mut gpui::VisualTestContext) {
        let h = hits.clone();
        let h2 = hits.clone();
        open_fluent_test_window(cx, move |_, cx| {
            MenuBar::new(cx)
                .menu(
                    "&File",
                    vec![
                        ContextMenuItem::submenu(
                            "&Recent",
                            vec![ContextMenuItem::action("Doc", move |_, _, _| {
                                h.borrow_mut().push("doc")
                            })],
                        ),
                        ContextMenuItem::action("E&xit", move |_, _, _| {
                            h2.borrow_mut().push("exit")
                        }),
                    ],
                )
                .menu(
                    "&Edit",
                    vec![ContextMenuItem::action("&Undo", move |_, _, _| {
                        hits.borrow_mut().push("undo")
                    })],
                )
        })
    }

    #[gpui::test]
    fn f10_focuses_bar_and_arrows_traverse_menus(cx: &mut TestAppContext) {
        let hits = Default::default();
        let (bar, cx) = keyboard_bar(cx, hits);
        let handle = bar.read_with(cx, |bar, _| bar.focus_handle.clone());
        cx.assert_nothing_focused();

        cx.type_keys("f10");
        cx.assert_focused(&handle);
        bar.read_with(cx, |bar, _| assert_eq!(bar.open_index, None));

        cx.type_keys("down");
        bar.read_with(cx, |bar, _| {
            assert_eq!(bar.open_index, Some(0));
            assert_eq!(bar.selected_path, vec![0]);
        });

        cx.type_keys("right");
        bar.read_with(cx, |bar, _| {
            assert_eq!(bar.open_path, vec![0]);
            assert_eq!(bar.selected_path, vec![0, 0]);
        });

        cx.type_keys("left");
        bar.read_with(cx, |bar, _| assert_eq!(bar.selected_path, vec![0]));

        cx.type_keys("down right");
        bar.read_with(cx, |bar, _| {
            assert_eq!(
                bar.open_index,
                Some(1),
                "right on a leaf moves to the next menu"
            );
        });
    }

    #[gpui::test]
    fn access_keys_open_menus_and_invoke_items(cx: &mut TestAppContext) {
        let hits: std::rc::Rc<std::cell::RefCell<Vec<&'static str>>> = Default::default();
        let (bar, cx) = keyboard_bar(cx, hits.clone());

        cx.type_keys("f10 e");
        bar.read_with(cx, |bar, _| assert_eq!(bar.open_index, Some(1)));
        cx.type_keys("u");
        assert_eq!(*hits.borrow(), vec!["undo"]);

        cx.executor().advance_clock(Duration::from_millis(200));
        cx.type_keys("f f");
        bar.read_with(cx, |bar, _| assert_eq!(bar.open_index, Some(0)));
        cx.type_keys("r");
        bar.read_with(cx, |bar, _| assert_eq!(bar.selected_path, vec![0, 0]));
        cx.type_keys("left x");
        assert_eq!(*hits.borrow(), vec!["undo", "exit"]);
    }

    #[gpui::test]
    fn alt_access_key_opens_menu_from_anywhere(cx: &mut TestAppContext) {
        let (bar, cx) = keyboard_bar(cx, Default::default());
        let handle = bar.read_with(cx, |bar, _| bar.focus_handle.clone());

        cx.type_keys("alt-e");
        cx.assert_focused(&handle);
        bar.read_with(cx, |bar, _| {
            assert_eq!(bar.open_index, Some(1));
            assert_eq!(bar.selected_path, vec![0]);
        });
    }

    #[gpui::test]
    fn tapping_alt_focuses_bar(cx: &mut TestAppContext) {
        let (bar, cx) = keyboard_bar(cx, Default::default());
        let handle = bar.read_with(cx, |bar, _| bar.focus_handle.clone());

        cx.type_keys("alt");
        cx.assert_focused(&handle);
    }

    #[gpui::test]
    fn escape_closes_menu_then_f10_dismisses_bar(cx: &mut TestAppContext) {
        let (bar, cx) = keyboard_bar(cx, Default::default());
        let handle = bar.read_with(cx, |bar, _| bar.focus_handle.clone());

        cx.type_keys("f10 down escape");
        cx.executor().advance_clock(Duration::from_millis(200));
        bar.read_with(cx, |bar, _| assert_eq!(bar.open_index, None));
        cx.assert_focused(&handle);

        cx.type_keys("f10");
        cx.assert_not_focused(&handle);
    }

    fn submenu_bar(cx: &mut TestAppContext) -> (Entity<MenuBar>, &mut gpui::VisualTestContext) {
        open_fluent_test_window(cx, |_, cx| {
            MenuBar::new(cx)
                .menu("File", vec![ContextMenuItem::action("New", |_, _, _| {})])
                .menu(
                    "Help",
                    vec![
                        ContextMenuItem::action("About", |_, _, _| {}),
                        ContextMenuItem::submenu(
                            "More",
                            vec![
                                ContextMenuItem::action("Inner", |_, _, _| {}),
                                ContextMenuItem::submenu(
                                    "Deeper",
                                    vec![ContextMenuItem::action("Leaf", |_, _, _| {})],
                                ),
                            ],
                        ),
                    ],
                )
        })
    }

    fn open_in_window(
        bar: &Entity<MenuBar>,
        cx: &mut gpui::VisualTestContext,
        index: usize,
        width: f32,
        open_path: Vec<usize>,
    ) {
        cx.simulate_resize(gpui::size(px(width), px(400.)));
        cx.run_until_parked();
        cx.accessibility_snapshot();
        bar.update(cx, |bar, cx| {
            bar.open_menu(index, false);
            bar.open_path = open_path;
            cx.notify();
        });
        // Trigger bounds are measured in prepaint and read on the next render.
        cx.accessibility_snapshot();
        cx.accessibility_snapshot();
    }

    #[gpui::test]
    fn dropdown_stays_attached_below_trigger_near_the_right_edge(cx: &mut TestAppContext) {
        let (bar, cx) = submenu_bar(cx);
        // Narrower than trigger.left + the 180px minimum dropdown width.
        open_in_window(&bar, cx, 1, 240.0, Vec::new());

        let trigger = bar.read_with(cx, |bar, _| {
            bar.trigger_bounds[1]
                .lock()
                .unwrap()
                .expect("trigger measured")
        });
        let first = cx
            .selector_bounds("menu-item-row-[0]")
            .expect("dropdown row");
        assert!(
            first.top() >= trigger.bottom(),
            "{first:?} covers the bar {trigger:?}"
        );
        assert!(first.right() <= px(240. - 8. + 1.), "{first:?}");
        assert!(
            first.left() <= trigger.right() && first.right() >= trigger.left(),
            "dropdown detached from trigger: {first:?} vs {trigger:?}"
        );
    }

    #[gpui::test]
    fn bar_submenu_flips_left_and_lines_up_with_its_row(cx: &mut TestAppContext) {
        let (bar, cx) = submenu_bar(cx);
        // The second-level submenu opens right of the dropdown (x ~50..250 and
        // ~250..450); a third level would need to reach 650, so it flips left.
        open_in_window(&bar, cx, 1, 640.0, vec![1, 1]);

        let parent = cx
            .selector_bounds("menu-item-row-[1, 1]")
            .expect("parent row");
        let child = cx
            .selector_bounds("menu-item-row-[1, 1, 0]")
            .expect("child row");
        assert_eq!(child.top(), parent.top());
        assert!(child.left() >= px(8.), "{child:?}");
        assert!(
            child.right() <= parent.left() + px(2.),
            "did not flip left: {child:?} vs {parent:?}"
        );
        assert!(child.right() <= px(640. - 8. + 1.), "{child:?}");
    }

    #[gpui::test]
    fn clicking_outside_closes_the_bar_dropdown(cx: &mut TestAppContext) {
        let (bar, cx) = submenu_bar(cx);
        open_in_window(&bar, cx, 0, 800.0, Vec::new());
        cx.click_at(
            point(px(700.), px(350.)),
            gpui::MouseButton::Left,
            gpui::Modifiers::none(),
        );
        bar.read_with(cx, |bar, _| assert!(bar.closing));
    }

    /// The bar is 32px, the chrome height (WI-3259).
    #[gpui::test]
    fn menu_bar_is_chrome_height(cx: &mut TestAppContext) {
        let (_bar, cx) = submenu_bar(cx);
        cx.run_until_parked();
        let bar = cx.selector_bounds("menu-bar").expect("menu bar");
        assert_eq!(f32::from(bar.size.height), 32.0, "menu bar height");
    }
    #[gpui::test]
    fn enter_press_and_release_invokes_selected_item_once(cx: &mut TestAppContext) {
        let hits: std::rc::Rc<std::cell::RefCell<Vec<&'static str>>> = Default::default();
        let (bar, cx) = keyboard_bar(cx, hits.clone());

        cx.type_keys("f10 e");
        bar.read_with(cx, |bar, _| assert_eq!(bar.open_index, Some(1)));
        bar.update(cx, |bar, _| bar.selected_path = vec![0]);
        crate::roving::test_support::press(cx, "enter");
        assert_eq!(*hits.borrow(), vec!["undo"]);
    }

    #[gpui::test]
    fn enter_press_and_release_opens_focused_menu_once(cx: &mut TestAppContext) {
        let hits = Default::default();
        let (bar, cx) = keyboard_bar(cx, hits);

        cx.type_keys("f10");
        crate::roving::test_support::press(cx, "enter");
        bar.read_with(cx, |bar, _| assert_eq!(bar.open_index, Some(0)));
    }

    #[gpui::test]
    fn long_label_keeps_gap_before_shortcut(cx: &mut TestAppContext) {
        let (bar, vcx) = open_fluent_test_window(cx, |_, cx| {
            MenuBar::new(cx).menu(
                "File",
                vec![
                    ContextMenuItem::action("Add torrent file…", |_, _, _| {}).shortcut("Ctrl+O"),
                    ContextMenuItem::action("Add torrent from magnet link…", |_, _, _| {})
                        .shortcut("Ctrl+Shift+O"),
                ],
            )
        });
        bar.update(vcx, |bar, cx| {
            bar.open_menu(0, false);
            cx.notify();
        });
        vcx.run_until_parked();
        let menu_max = fluent_core::ComponentTokens::default().menu_max_width;
        for (label, label_sel, column_sel, text_sel) in [
            (
                "Add torrent file…",
                "menu-label-Add torrent file…",
                "menu-shortcut-Ctrl+O",
                "menu-shortcut-text-Ctrl+O",
            ),
            (
                "Add torrent from magnet link…",
                "menu-label-Add torrent from magnet link…",
                "menu-shortcut-Ctrl+Shift+O",
                "menu-shortcut-text-Ctrl+Shift+O",
            ),
        ] {
            let label_box = vcx.debug_bounds(label_sel).expect("label bounds");
            let column = vcx
                .debug_bounds(column_sel)
                .expect("shortcut column bounds");
            let text = vcx.debug_bounds(text_sel).expect("shortcut text bounds");
            assert!(
                label_box.right() <= column.left(),
                "{label}: label {label_box:?} overlaps shortcut {column:?}"
            );
            let gap = text.left() - label_box.right();
            assert!(
                gap >= gpui::px(24.0),
                "{label}: only {gap:?} between label and shortcut"
            );
            assert!(
                label_box.size.width > gpui::px(100.0),
                "{label}: label crushed to {label_box:?}"
            );
            assert!(
                column.right() - label_box.left() <= gpui::px(menu_max),
                "{label}: popup content exceeds menu_max_width"
            );
        }
    }

    #[gpui::test]
    fn menu_bar_and_items_expose_clean_accessible_names(cx: &mut TestAppContext) {
        let (bar, vcx) = open_fluent_test_window(cx, |_, cx| {
            MenuBar::new(cx)
                .aria_label("Application menu")
                .menu(
                    "&File",
                    vec![
                        MenuItemDef::action("&Open", |_, _, _| {}),
                        MenuItemDef::action("Save && &Exit", |_, _, _| {}),
                    ],
                )
                .menu("&Edit", vec![MenuItemDef::action("&Copy", |_, _, _| {})])
        });
        bar.update(vcx, |bar, cx| {
            bar.open_menu(0, false);
            cx.notify();
        });
        vcx.run_until_parked();
        let snapshot = vcx.accessibility_snapshot().join("\n");
        assert!(
            snapshot.contains("MenuBar \"Application menu\""),
            "{snapshot}"
        );
        assert!(snapshot.contains("MenuItem \"File\""), "{snapshot}");
        assert!(snapshot.contains("MenuItem \"Edit\""), "{snapshot}");
        assert!(snapshot.contains("MenuItem \"Open\""), "{snapshot}");
        assert!(snapshot.contains("MenuItem \"Save & Exit\""), "{snapshot}");
        assert!(!snapshot.contains("\"&File\""), "{snapshot}");
        assert!(!snapshot.contains("\"&Open\""), "{snapshot}");
    }

    #[gpui::test]
    fn menu_bar_has_default_accessible_name(cx: &mut TestAppContext) {
        let (_bar, vcx) = open_fluent_test_window(cx, |_, cx| {
            MenuBar::new(cx).menu("&File", vec![MenuItemDef::action("&New", |_, _, _| {})])
        });
        let snapshot = vcx.accessibility_snapshot().join("\n");
        assert!(snapshot.contains("MenuBar \"Menu bar\""), "{snapshot}");
    }
}
