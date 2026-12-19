use std::sync::Arc;

use fluent_core::{system_reduced_motion, TextRampExt as _, Theme, ThemeMode, ThemeProvider as _};
use fluent_layout::{modal::ModalStack, ModalHost, ToastStack, Workspace};
use gpui::{
    div, point, prelude::*, px, size, App, AssetSource, Bounds, Context, Entity, IntoElement,
    Render, SharedString, TitlebarOptions, Window, WindowBounds, WindowDecorations, WindowOptions,
};

use crate::{
    assets::FluentAssets, chrome::wrap_with_chrome, title_bar::TitleBar, window_title::WindowTitle,
};

const DEFAULT_W: f32 = 1280.0;
const DEFAULT_H: f32 = 800.0;

type WindowShouldCloseHandler = Box<dyn Fn(&mut Window, &mut App) -> bool>;

struct ThemeRoot<V: Render + 'static> {
    content: Entity<V>,
    last_window_title: SharedString,
}

impl<V: Render + 'static> ThemeRoot<V> {
    fn new(cx: &mut Context<Self>, content: Entity<V>) -> Self {
        let themed_content = content.clone();
        cx.observe_global::<Theme>(move |_, cx| {
            themed_content.update(cx, |_, cx| cx.notify());
            cx.notify();
        })
        .detach();

        cx.observe_global::<WindowTitle>(|_, cx| cx.notify())
            .detach();

        let last_window_title = cx
            .try_global::<WindowTitle>()
            .map(|title| title.title().clone())
            .unwrap_or_default();

        Self {
            content,
            last_window_title,
        }
    }
}

impl<V: Render + 'static> Render for ThemeRoot<V> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(title) = cx.try_global::<WindowTitle>() {
            let next_title = title.title().clone();
            if self.last_window_title != next_title {
                window.set_window_title(next_title.as_ref());
                self.last_window_title = next_title;
            }
        }

        // Root text style: body ramp with a whole-pixel line height and themed
        // foreground color, so text that sets neither does not inherit gpui's
        // 1.618x line height or black `#000000` foreground on dark surfaces.
        let theme = cx.theme();
        let body = theme.typography.body;
        let on_neutral = theme.colors.on_neutral;
        div()
            .size_full()
            .text_ramp(&body)
            .text_color(on_neutral)
            .child(self.content.clone())
    }
}

/// Builder for a FluentGUI application.
///
/// ```no_run
/// use fluent_app::FluentApp;
/// use gpui::{div, prelude::*, Context, Window};
///
/// struct Workspace;
///
/// impl Render for Workspace {
///     fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
///         div().child("Hello")
///     }
/// }
///
/// FluentApp::new("MyApp")
///     .window_size(1440.0, 900.0)
///     .window_min_size(800.0, 600.0)
///     .dark_theme()
///     .run(|cx| cx.new(|_| Workspace));
/// ```
pub struct FluentApp {
    title: SharedString,
    window_w: f32,
    window_h: f32,
    window_min_size: Option<(f32, f32)>,
    window_position: Option<(f32, f32)>,
    app_id: Option<String>,
    window_status: Option<SharedString>,
    on_window_should_close: Option<WindowShouldCloseHandler>,
    theme_mode: ThemeMode,
    reduced_motion: Option<bool>,
    assets: Option<Arc<dyn AssetSource>>,
}

impl FluentApp {
    /// Public API item.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            window_w: DEFAULT_W,
            window_h: DEFAULT_H,
            window_min_size: None,
            window_position: None,
            app_id: None,
            window_status: None,
            on_window_should_close: None,
            theme_mode: ThemeMode::Dark,
            reduced_motion: None,
            assets: None,
        }
    }

    /// Public API item.
    pub fn window_size(mut self, w: f32, h: f32) -> Self {
        self.window_w = w;
        self.window_h = h;
        self
    }

    /// Public API item.
    pub fn window_min_size(mut self, w: f32, h: f32) -> Self {
        self.window_min_size = Some((w, h));
        self
    }

    /// Open the window with its top-left corner at `(x, y)` in screen
    /// coordinates (logical pixels), instead of centred.
    ///
    /// The window is clamped to the display it overlaps most so it cannot
    /// open off-screen; if it overlaps no connected display (for example a
    /// saved position from a monitor that is gone) it is centred as usual.
    /// Pair with [`window_bounds`] to save the position on close.
    pub fn window_position(mut self, x: f32, y: f32) -> Self {
        self.window_position = Some((x, y));
        self
    }

    /// Set the desktop application id used by platforms that group windows.
    pub fn app_id(mut self, app_id: impl Into<String>) -> Self {
        self.app_id = Some(app_id.into());
        self
    }

    /// Set the initial generic status associated with the window title.
    pub fn window_status(mut self, status: impl Into<SharedString>) -> Self {
        self.window_status = Some(status.into());
        self
    }

    /// Register a generic close guard for app lifecycle integrations.
    ///
    /// Return `false` to prevent the platform close request.
    pub fn on_window_should_close(
        mut self,
        handler: impl Fn(&mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.on_window_should_close = Some(Box::new(handler));
        self
    }

    /// Public API item.
    pub fn dark_theme(mut self) -> Self {
        self.theme_mode = ThemeMode::Dark;
        self
    }

    /// Public API item.
    pub fn light_theme(mut self) -> Self {
        self.theme_mode = ThemeMode::Light;
        self
    }

    /// Follow the operating system's light or dark preference.
    pub fn system_theme(mut self) -> Self {
        self.theme_mode = ThemeMode::System;
        self
    }

    /// Override the operating system's reduced-motion preference (`true` disables
    /// non-essential animations and shortens transitions to 0 ms; `false` forces
    /// normal motion). When unset, [`FluentApp::run`] follows [`system_reduced_motion`].
    pub fn reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = Some(reduced_motion);
        self
    }

    /// Public API item.
    pub fn assets(mut self, assets: impl AssetSource) -> Self {
        self.assets = Some(Arc::new(assets));
        self
    }

    /// Launch the application.
    ///
    /// The `build` closure runs on the main thread with `&mut App` and must
    /// return the root `Entity<V>` to display as the window's content.
    pub fn run<V: Render + 'static>(self, build: impl FnOnce(&mut App) -> Entity<V> + 'static) {
        let title = self.title.clone();
        let w = self.window_w;
        let h = self.window_h;
        let min_size = self.window_min_size;
        let position = self.window_position;
        let app_id = self.app_id;
        let window_status = self.window_status;
        let on_window_should_close = self.on_window_should_close;
        let theme_mode = self.theme_mode;
        let reduced_motion = self.reduced_motion;
        let assets = self.assets;

        gpui_platform::application()
            .with_assets(FluentAssets::new(assets))
            .run(move |cx: &mut App| {
                let initial_reduced_motion =
                    reduced_motion.unwrap_or_else(|| cx.reduce_motion() || system_reduced_motion());
                cx.set_reduce_motion(initial_reduced_motion);
                let apply_system_theme = |cx: &mut App, appearance| {
                    match ThemeMode::from_window_appearance(appearance) {
                        ThemeMode::Dark => Theme::apply_dark(cx),
                        ThemeMode::Light => Theme::apply_light(cx),
                        ThemeMode::System => unreachable!(),
                    }
                };
                match theme_mode {
                    ThemeMode::Dark => Theme::apply_dark(cx),
                    ThemeMode::Light => Theme::apply_light(cx),
                    ThemeMode::System => {
                        if cx.high_contrast() {
                            Theme::apply_high_contrast(cx);
                        } else {
                            apply_system_theme(cx, cx.window_appearance());
                        }
                        cx.on_high_contrast_change(move |cx| {
                            if cx.high_contrast() {
                                Theme::apply_high_contrast(cx);
                            } else {
                                apply_system_theme(cx, cx.window_appearance());
                            }
                        })
                        .detach();
                    }
                }
                init_app_services(cx);
                Theme::set_reduced_motion(cx, initial_reduced_motion);
                let mut window_title = WindowTitle::new(title.clone());
                if let Some(status) = window_status.clone() {
                    window_title = window_title.with_status(status);
                }
                cx.set_global(window_title);

                let mut bounds = Bounds::centered(None, size(px(w), px(h)), cx);
                if let Some((x, y)) = position {
                    let displays: Vec<_> = cx
                        .displays()
                        .iter()
                        .map(|d| {
                            let b = d.bounds();
                            (
                                f32::from(b.origin.x),
                                f32::from(b.origin.y),
                                f32::from(b.size.width),
                                f32::from(b.size.height),
                            )
                        })
                        .collect();
                    if let Some((x, y)) = clamp_position((x, y, w, h), &displays) {
                        bounds.origin = point(px(x), px(y));
                    }
                }

                cx.open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        window_min_size: min_size.map(|(w, h)| size(px(w), px(h))),
                        app_id: app_id.clone(),
                        titlebar: Some(TitlebarOptions {
                            title: Some(title.clone()),
                            appears_transparent: true,
                            traffic_light_position: None,
                        }),
                        window_decorations: Some(WindowDecorations::Client),
                        ..Default::default()
                    },
                    move |window, cx: &mut App| {
                        if theme_mode == ThemeMode::System {
                            window
                                .observe_window_appearance(move |window, cx| {
                                    apply_system_theme(cx, window.appearance());
                                })
                                .detach();
                        }
                        if let Some(app_id) = app_id.as_deref() {
                            window.set_app_id(app_id);
                        }
                        if let Some(handler) = on_window_should_close {
                            window
                                .on_window_should_close(cx, move |window, cx| handler(window, cx));
                        }
                        let root = build(cx);
                        let chromed = wrap_with_chrome(root, cx);
                        cx.new(|cx| ThemeRoot::new(cx, chromed))
                    },
                )
                .detach_and_log_err(cx);

                cx.activate(true);
            });
    }
}

/// Current window bounds as `(x, y, width, height)` in screen coordinates
/// (logical pixels).
///
/// Call it from a close handler (see [`FluentApp::on_window_should_close`])
/// to save the geometry, then feed `x`/`y` back to
/// [`FluentApp::window_position`] and `width`/`height` to
/// [`FluentApp::window_size`] on the next launch. When the window is
/// maximised or fullscreen this returns its restore bounds, so the saved
/// geometry is the normal windowed one.
pub fn window_bounds(window: &Window) -> (f32, f32, f32, f32) {
    let b = match window.window_bounds() {
        WindowBounds::Windowed(b) => b,
        WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => b,
    };
    (
        f32::from(b.origin.x),
        f32::from(b.origin.y),
        f32::from(b.size.width),
        f32::from(b.size.height),
    )
}

/// Clamp a `(x, y, w, h)` window rectangle into the display it overlaps most.
/// Displays are `(x, y, w, h)`. Returns the adjusted origin, or `None` when
/// the rectangle overlaps no display.
fn clamp_position(
    (x, y, w, h): (f32, f32, f32, f32),
    displays: &[(f32, f32, f32, f32)],
) -> Option<(f32, f32)> {
    let overlap = |d: &(f32, f32, f32, f32)| {
        let ow = (x + w).min(d.0 + d.2) - x.max(d.0);
        let oh = (y + h).min(d.1 + d.3) - y.max(d.1);
        if ow > 0.0 && oh > 0.0 {
            ow * oh
        } else {
            0.0
        }
    };
    let best = displays
        .iter()
        .map(|d| (overlap(d), d))
        .filter(|(a, _)| *a > 0.0)
        .max_by(|a, b| a.0.total_cmp(&b.0))?
        .1;
    let max_x = (best.0 + best.2 - w).max(best.0);
    let max_y = (best.1 + best.3 - h).max(best.1);
    Some((x.clamp(best.0, max_x), y.clamp(best.1, max_y)))
}

/// Create a `TitleBar` entity — include as the first child of your `Workspace`.
pub fn title_bar(title: impl Into<SharedString>, cx: &mut App) -> Entity<TitleBar> {
    let t = title.into();
    cx.new(|cx| TitleBar::new(cx, t))
}

/// Create a `TitleBar` entity whose title/status follow the global
/// [`WindowTitle`] state.
pub fn window_title_bar(cx: &mut App) -> Entity<TitleBar> {
    cx.new(TitleBar::from_window_title)
}

/// Create a [`Workspace`] pre-wired with the frameless [`TitleBar`] (following
/// [`WindowTitle`]) and a [`ModalHost`] so window chrome and modals work out of
/// the box inside a [`FluentApp`].
pub fn workspace(cx: &mut Context<Workspace>) -> Workspace {
    let bar = cx.new(TitleBar::from_window_title);
    let modal_host = cx.new(ModalHost::new);
    Workspace::new(cx)
        .title_bar(bar.into())
        .modal_host(modal_host)
}

/// Per-app global services every [`FluentApp`] starts with. `run` calls this
/// once the theme is applied, and the tests drive the same function.
pub(crate) fn init_app_services(cx: &mut App) {
    ModalStack::init(cx);
    ToastStack::init(cx);
    fluent_primitives::install_focus_keybindings(cx);
}

#[cfg(test)]
mod tests {
    use super::{clamp_position, init_app_services, FluentApp};
    use fluent_primitives::{Button, Checkbox};
    use fluent_test_utils::{open_fluent_test_window, FluentInteractionExt as _};
    use gpui::{
        div, Context, IntoElement, ParentElement as _, Render, TestAppContext, VisualTestContext,
        Window,
    };
    use std::{cell::RefCell, rc::Rc};

    struct Two(Rc<RefCell<Vec<&'static str>>>);

    impl Render for Two {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (a, b) = (self.0.clone(), self.0.clone());
            div()
                .child(
                    Button::new("first")
                        .label("First")
                        .on_click(move |_, _, _| {
                            a.borrow_mut().push("first");
                        }),
                )
                .child(
                    Checkbox::new("second")
                        .label("Second")
                        .on_click(move |_, _, _, _| b.borrow_mut().push("second")),
                )
        }
    }

    /// Key-down then key-up, like a real key press.
    fn press(cx: &mut VisualTestContext, keys: &'static str) {
        use gpui::InputEvent as _;
        for key in keys.split(' ') {
            cx.type_keys(key);
            let keystroke = gpui::Keystroke::parse(key).expect("valid test keystroke");
            cx.update(|window, app| {
                window.dispatch_event(
                    gpui::KeyUpEvent {
                        keystroke,
                        scan_code: None,
                    }
                    .to_platform_input(),
                    app,
                );
            });
            settle(cx);
        }
    }

    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, app| window.draw(app).clear(app));
    }

    /// Regression for WI-4840: the app is set up through the startup path only
    /// (no explicit `install_focus_keybindings`), and a real `tab` must move focus.
    #[gpui::test]
    fn tab_moves_focus_in_an_app_started_like_fluent_app_run(cx: &mut TestAppContext) {
        let log = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = open_fluent_test_window(cx, {
            let log = log.clone();
            move |_, _| Two(log)
        });
        cx.update(|_, app| init_app_services(app));
        settle(cx);

        press(cx, "tab");
        assert!(cx.update(|w, _| w.last_input_was_keyboard()));
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["first"]);

        press(cx, "tab enter");
        assert_eq!(*log.borrow(), ["first", "second"]);

        press(cx, "shift-tab enter");
        assert_eq!(*log.borrow(), ["first", "second", "first"]);
    }

    /// Installing twice must not move focus twice per press.
    #[gpui::test]
    fn init_twice_does_not_double_move_focus(cx: &mut TestAppContext) {
        let log = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = open_fluent_test_window(cx, {
            let log = log.clone();
            move |_, _| Two(log)
        });
        cx.update(|_, app| {
            init_app_services(app);
            init_app_services(app);
        });
        settle(cx);
        press(cx, "tab enter");
        assert_eq!(*log.borrow(), ["first"]);
    }

    const DISPLAY: (f32, f32, f32, f32) = (0.0, 0.0, 1920.0, 1080.0);

    #[test]
    fn builder_stores_window_position() {
        let app = FluentApp::new("App").window_position(40.0, 50.0);

        assert_eq!(app.window_position, Some((40.0, 50.0)));
    }

    #[test]
    fn clamp_keeps_on_screen_position() {
        let r = clamp_position((100.0, 200.0, 800.0, 600.0), &[DISPLAY]);
        assert_eq!(r, Some((100.0, 200.0)));
    }

    #[test]
    fn clamp_pulls_partly_off_screen_window_back() {
        let r = clamp_position((1500.0, -50.0, 800.0, 600.0), &[DISPLAY]);
        assert_eq!(r, Some((1120.0, 0.0)));
    }

    #[test]
    fn clamp_rejects_position_on_missing_display() {
        let r = clamp_position((5000.0, 100.0, 800.0, 600.0), &[DISPLAY]);
        assert_eq!(r, None);
        assert_eq!(clamp_position((0.0, 0.0, 10.0, 10.0), &[]), None);
    }

    #[test]
    fn clamp_picks_display_with_most_overlap() {
        let right = (1920.0, 0.0, 1920.0, 1080.0);
        let r = clamp_position((1800.0, 100.0, 800.0, 600.0), &[DISPLAY, right]);
        assert_eq!(r, Some((1920.0, 100.0)));
    }

    #[test]
    fn builder_stores_window_min_size() {
        let app = FluentApp::new("App").window_min_size(800.0, 600.0);

        assert_eq!(app.window_min_size, Some((800.0, 600.0)));
    }

    #[test]
    fn builder_stores_app_id_and_status() {
        let app = FluentApp::new("App")
            .app_id("org.example.App")
            .window_status("Ready")
            .reduced_motion(true);

        assert_eq!(app.app_id.as_deref(), Some("org.example.App"));
        assert_eq!(
            app.window_status.as_ref().map(|s| s.as_ref()),
            Some("Ready")
        );
        assert_eq!(app.reduced_motion, Some(true));
    }

    #[gpui::test]
    fn workspace_helper_wires_title_bar_and_modal_host(cx: &mut TestAppContext) {
        let (ws, _vcx) = open_fluent_test_window(cx, |_, cx| {
            cx.set_global(super::WindowTitle::new("Demo"));
            super::workspace(cx)
        });
        ws.read_with(cx, |ws, _| {
            assert!(ws.title_bar.is_some(), "workspace should include TitleBar");
            assert!(
                ws.modal_host.is_some(),
                "workspace should include ModalHost"
            );
        });
    }
}
