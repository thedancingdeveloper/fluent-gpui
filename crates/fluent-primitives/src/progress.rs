use fluent_core::ThemeProvider as _;
use gpui::{
    div, ease_out_quint, prelude::*, px, relative, Animation, AnimationExt as _, App, Div,
    ElementId, Hsla, IntoElement, RenderOnce, Role, SharedString, Stateful, Window,
};

const MEDIUM_HEIGHT: f32 = 4.0;
const LARGE_HEIGHT: f32 = 8.0;
const INDETERMINATE_WIDTH: f32 = 0.3;

#[derive(Clone, Copy, Default)]
enum ProgressStatus {
    #[default]
    Neutral,
    Success,
    Warning,
    Error,
}

/// A horizontal progress bar.
///
/// Determinate values are clamped to `[0.0, 1.0]`. Use [`Self::indeterminate`]
/// when progress is active but its completion cannot be calculated.
#[derive(IntoElement)]
pub struct ProgressBar {
    id: ElementId,
    value: f32,
    indeterminate: bool,
    height: f32,
    status: ProgressStatus,
    value_text: Option<SharedString>,
    aria_label: Option<SharedString>,
}

impl ProgressBar {
    #[track_caller]
    /// Creates a new instance for use in a Fluent interface.
    pub fn new(value: f32) -> Self {
        Self {
            id: core::panic::Location::caller().into(),
            value: clamp_value(value),
            indeterminate: false,
            height: MEDIUM_HEIGHT,
            status: ProgressStatus::Neutral,
            value_text: None,
            aria_label: None,
        }
    }

    /// Sets the element id, which is also the id of the bar's accessibility node.
    /// Defaults to the caller's source location, so two bars built at the same
    /// call site (in a loop) need distinct ids.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Animate a segment across the track instead of showing a fixed value.
    pub fn indeterminate(mut self) -> Self {
        self.indeterminate = true;
        self
    }

    /// Human-readable value announced by assistive technology, e.g.
    /// `"412 of 900 MB"`. Defaults to a percentage for determinate bars.
    pub fn value_text(mut self, text: impl Into<SharedString>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    /// Sets the accessible name announced by assistive technology.
    /// Defaults to `"Progress"`.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Use the standard medium thickness.
    pub fn medium(mut self) -> Self {
        self.height = MEDIUM_HEIGHT;
        self
    }

    /// Use the standard large thickness.
    pub fn large(mut self) -> Self {
        self.height = LARGE_HEIGHT;
        self
    }

    /// Set a custom thickness in logical pixels.
    pub fn height(mut self, px: f32) -> Self {
        self.height = px;
        self
    }

    /// Sets the success configuration for this control.
    pub fn success(mut self) -> Self {
        self.status = ProgressStatus::Success;
        self
    }

    /// Sets the warning configuration for this control.
    pub fn warning(mut self) -> Self {
        self.status = ProgressStatus::Warning;
        self
    }

    /// Sets the error configuration for this control.
    pub fn error(mut self) -> Self {
        self.status = ProgressStatus::Error;
        self
    }
}

fn clamp_value(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

fn default_value_text(value: f32) -> String {
    format!("{}%", (value * 100.0).round() as u32)
}

fn a11y_base(
    id: ElementId,
    value: f32,
    indeterminate: bool,
    aria_label: Option<SharedString>,
) -> Stateful<Div> {
    let label = aria_label.unwrap_or_else(|| SharedString::from("Progress"));
    let progress = div()
        .id(id)
        .role(Role::ProgressIndicator)
        .aria_label(label)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(1.0);

    if indeterminate {
        progress
    } else {
        progress
            .aria_numeric_value(value.into())
            .aria_value(default_value_text(value))
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Value changes tween over the fast duration; the first render, and a
        // value that has not changed, draw the bar at its value.
        let change = (!self.indeterminate).then(|| {
            let fast = cx.theme().motion().fast_duration();
            fluent_core::track_value_change(
                (self.id.clone(), "value"),
                self.value,
                fast,
                window,
                cx,
            )
        });
        let theme = cx.theme();
        let colors = &theme.colors;
        let indicator_color: Hsla = match self.status {
            ProgressStatus::Neutral => colors.accent,
            ProgressStatus::Success => colors.status_success,
            ProgressStatus::Warning => colors.status_warning,
            ProgressStatus::Error => colors.status_error,
        };

        let indicator = if self.indeterminate {
            if cx.reduce_motion() || theme.motion().fast_duration().is_zero() {
                div()
                    .h_full()
                    .w_full()
                    .rounded(px(theme.radii.pill))
                    .bg(indicator_color)
                    .opacity(0.6)
                    .into_any_element()
            } else {
                let duration = theme.motion().progress_loop();
                let animation_id = (self.id.clone(), "animation");
                div()
                    .absolute()
                    .h_full()
                    .w(relative(INDETERMINATE_WIDTH))
                    .rounded(px(theme.radii.pill))
                    .bg(indicator_color)
                    .with_animation(
                        animation_id,
                        Animation::new(duration).repeat(),
                        |segment, delta| {
                            segment.left(relative(
                                delta * (1.0 + INDETERMINATE_WIDTH) - INDETERMINATE_WIDTH,
                            ))
                        },
                    )
                    .into_any_element()
            }
        } else {
            let motion = theme.motion();
            let change = change.expect("tracked for determinate bars");
            let fill = div()
                .debug_selector(|| "progress-fill".into())
                .h_full()
                .rounded(px(theme.radii.pill))
                .bg(indicator_color);
            if change.generation == 0 {
                fill.w(relative(change.to)).into_any_element()
            } else {
                let (from, to) = (change.from, change.to);
                fill.w(relative(to))
                    .with_animation(
                        (
                            self.id.clone(),
                            format!("value-tween-{}", change.generation),
                        ),
                        Animation::new(motion.fast_duration()).with_easing(ease_out_quint()),
                        move |fill, delta| fill.w(relative(from + (to - from) * delta)),
                    )
                    .into_any_element()
            }
        };

        let mut base = a11y_base(self.id, self.value, self.indeterminate, self.aria_label);
        if let (Some(text), false) = (self.value_text, self.indeterminate) {
            base = base.aria_value(text);
        }
        base.relative()
            .w_full()
            .h(px(self.height))
            .overflow_hidden()
            .rounded(px(theme.radii.pill))
            .bg(colors.neutral)
            .child(indicator)
    }
}

#[cfg(test)]
mod tests {
    use fluent_test_utils::{open_fluent_test_window, FluentInteractionExt as _};
    use gpui::{div, Context, Render, TestAppContext};

    struct TwoHost;

    impl Render for TwoHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            // Both bars come from one call site, so the default caller-location
            // id would be identical.
            let mut column = div().flex().flex_col();
            for n in 0..2_usize {
                column = column.child(ProgressBar::new(0.5).id(("progress", n)));
            }
            column
        }
    }

    /// Two instances in one window used to trip the duplicate accessibility
    /// node id assertion (debug builds); in-process, no real window or GPU.
    #[gpui::test]
    fn two_progress_bars_with_distinct_ids_render_in_one_window(cx: &mut TestAppContext) {
        let (_, cx) = open_fluent_test_window(cx, |_, _| TwoHost);
        let snapshot = cx.accessibility_snapshot();
        assert!(!snapshot.is_empty());
    }

    struct ValueHost(f32);

    impl Render for ValueHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(200.0))
                .child(ProgressBar::new(self.0).id("value-bar"))
        }
    }

    fn fill_width(cx: &mut gpui::VisualTestContext) -> f32 {
        cx.update(|window, app| window.draw(app).clear(app));
        f32::from(
            cx.selector_bounds("progress-fill")
                .expect("fill painted")
                .size
                .width,
        )
    }

    /// First render shows the value at once; a real change tweens and ends at the new value.
    #[gpui::test]
    fn determinate_value_tweens_only_on_change(cx: &mut TestAppContext) {
        let (host, cx) = open_fluent_test_window(cx, |_, _| ValueHost(0.25));
        assert_eq!(fill_width(cx), 50.0, "first render has no animation");

        host.update(cx, |h, cx| {
            h.0 = 0.75;
            cx.notify();
        });
        cx.run_until_parked();
        let early = fill_width(cx);
        assert!(early < 150.0, "change starts a tween, got {early}");

        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        let mid = fill_width(cx);
        assert!(mid > early && mid < 150.0, "mid-tween width {mid}");

        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
        assert_eq!(fill_width(cx), 150.0, "ends at the new value");
    }

    #[gpui::test]
    fn reduced_motion_snaps_progress_bar_value_immediately(cx: &mut TestAppContext) {
        let (host, cx) = open_fluent_test_window(cx, |_, _| ValueHost(0.25));
        cx.update(|_, app| fluent_core::Theme::set_reduced_motion(app, true));
        assert_eq!(fill_width(cx), 50.0);

        host.update(cx, |h, cx| {
            h.0 = 0.75;
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(
            fill_width(cx),
            150.0,
            "reduced motion skips tweening and jumps straight to target width"
        );
    }

    use super::*;

    #[test]
    fn clamps_determinate_value() {
        assert_eq!(ProgressBar::new(-0.25).value, 0.0);
        assert_eq!(ProgressBar::new(0.4).value, 0.4);
        assert_eq!(ProgressBar::new(1.25).value, 1.0);
        assert_eq!(ProgressBar::new(f32::NAN).value, 0.0);
    }

    #[test]
    fn default_value_text_is_percentage() {
        assert_eq!(default_value_text(0.456), "46%");
    }

    #[test]
    fn exposes_progress_role_and_value() {
        let element = a11y_base("progress-test".into(), 0.4, false, None);
        assert_eq!(element.a11y_role(), Some(Role::ProgressIndicator));

        let mut node = gpui::accesskit::Node::new(Role::ProgressIndicator);
        element.write_a11y_info(&mut node);
        assert_eq!(node.label(), Some("Progress"));
        assert_eq!(node.numeric_value(), Some(f64::from(0.4_f32)));
        assert_eq!(node.min_numeric_value(), Some(0.0));
        assert_eq!(node.max_numeric_value(), Some(1.0));
    }

    #[test]
    fn custom_aria_label_overrides_default() {
        let element = a11y_base(
            "progress-custom".into(),
            0.75,
            false,
            Some(SharedString::from("Download progress")),
        );
        let mut node = gpui::accesskit::Node::new(Role::ProgressIndicator);
        element.write_a11y_info(&mut node);
        assert_eq!(node.label(), Some("Download progress"));
    }
}
