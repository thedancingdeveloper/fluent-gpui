use std::time::Duration;

use gpui::{
    div, ease_out_quint, prelude::*, px, Animation, AnimationExt as _, AnyElement, ElementId,
    IntoElement,
};

/// Motion timing defaults for lightweight Fluent-style UI transitions.
///
/// These values are intentionally modest: popup surfaces should feel responsive
/// and should not draw attention away from the command being performed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionCurve {
    /// Public API item.
    pub x1: f32,
    /// Public API item.
    pub y1: f32,
    /// Public API item.
    pub x2: f32,
    /// Public API item.
    pub y2: f32,
}

impl MotionCurve {
    /// Public API item.
    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1, y1, x2, y2 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// Public API item.
pub struct MotionTokens {
    /// Public API item.
    pub accelerate: MotionCurve,
    /// Public API item.
    pub decelerate: MotionCurve,
    /// Public API item.
    pub easy_ease: MotionCurve,
    /// Public API item.
    pub ultra_fast_duration_ms: u64,
    /// Public API item.
    pub fast_duration_ms: u64,
    /// Public API item.
    pub normal_duration_ms: u64,
    /// Public API item.
    pub slow_duration_ms: u64,
    /// Public API item.
    pub ultra_slow_duration_ms: u64,
    /// Public API item.
    pub popup_enter_duration_ms: u64,
    /// Public API item.
    pub popup_exit_duration_ms: u64,
    /// Public API item.
    pub spinner_loop_ms: u64,
    /// Public API item.
    pub pulse_loop_ms: u64,
    /// Public API item.
    pub skeleton_loop_ms: u64,
    /// Public API item.
    pub progress_loop_ms: u64,
    /// Public API item.
    pub popup_offset: f32,
    /// Public API item.
    pub toast_offset: f32,
    /// Public API item.
    pub popup_scale_delta: f32,
}

impl MotionTokens {
    /// Reduced-motion token set: zeroes transition durations and slide/scale
    /// deltas so enter/exit transitions complete immediately without spatial movement.
    pub fn reduced() -> Self {
        Self {
            ultra_fast_duration_ms: 0,
            fast_duration_ms: 0,
            normal_duration_ms: 0,
            slow_duration_ms: 0,
            ultra_slow_duration_ms: 0,
            popup_enter_duration_ms: 0,
            popup_exit_duration_ms: 0,
            popup_offset: 0.0,
            toast_offset: 0.0,
            popup_scale_delta: 0.0,
            ..Self::default()
        }
    }

    /// Public API item.
    pub fn popup_enter_duration(self) -> Duration {
        Duration::from_millis(self.popup_enter_duration_ms)
    }

    /// Public API item.
    pub fn popup_exit_duration(self) -> Duration {
        Duration::from_millis(self.popup_exit_duration_ms)
    }

    /// Duration of one spinner revolution.
    pub fn spinner_loop(self) -> Duration {
        Duration::from_millis(self.spinner_loop_ms)
    }

    /// Duration of one status-dot pulse.
    pub fn pulse_loop(self) -> Duration {
        Duration::from_millis(self.pulse_loop_ms)
    }

    /// Duration of one skeleton shimmer cycle.
    pub fn skeleton_loop(self) -> Duration {
        Duration::from_millis(self.skeleton_loop_ms)
    }

    /// Duration of one indeterminate progress sweep.
    pub fn progress_loop(self) -> Duration {
        Duration::from_millis(self.progress_loop_ms)
    }

    /// Public API item.
    pub fn ultra_fast_duration(self) -> Duration {
        Duration::from_millis(self.ultra_fast_duration_ms)
    }

    /// Public API item.
    pub fn fast_duration(self) -> Duration {
        Duration::from_millis(self.fast_duration_ms)
    }

    /// Public API item.
    pub fn normal_duration(self) -> Duration {
        Duration::from_millis(self.normal_duration_ms)
    }

    /// Public API item.
    pub fn slow_duration(self) -> Duration {
        Duration::from_millis(self.slow_duration_ms)
    }

    /// Public API item.
    pub fn ultra_slow_duration(self) -> Duration {
        Duration::from_millis(self.ultra_slow_duration_ms)
    }
}

impl Default for MotionTokens {
    fn default() -> Self {
        Self {
            accelerate: MotionCurve::new(0.9, 0.1, 1.0, 0.2),
            decelerate: MotionCurve::new(0.1, 0.9, 0.2, 1.0),
            easy_ease: MotionCurve::new(0.33, 0.0, 0.67, 1.0),
            ultra_fast_duration_ms: 50,
            fast_duration_ms: 100,
            normal_duration_ms: 167,
            slow_duration_ms: 300,
            ultra_slow_duration_ms: 500,
            popup_enter_duration_ms: 160,
            popup_exit_duration_ms: 160,
            spinner_loop_ms: 900,
            pulse_loop_ms: 1600,
            skeleton_loop_ms: 1500,
            progress_loop_ms: 1280,
            popup_offset: 2.0,
            toast_offset: 12.0,
            popup_scale_delta: 0.02,
        }
    }
}

/// Detect whether the operating system or user environment prefers reduced motion
/// on supported desktop platforms (Windows and Linux).
///
/// Precedence:
/// 1. `FLUENT_REDUCE_MOTION` environment variable (`1`/`true`/`yes`/`on` or
///    `0`/`false`/`no`/`off`).
/// 2. Platform preference:
///    - **Linux:** `GTK_ENABLE_ANIMATIONS=0`, or the `org.freedesktop.appearance`
///      `reduced-motion` portal setting (via `gdbus`), or `gsettings`
///      `org.gnome.desktop.interface` `enable-animations`.
///    - **Windows:** `HKCU\Control Panel\Desktop\WindowMetrics` `MinAnimate` (`"0"`)
///      or `HKCU\Control Panel\Desktop` `UserPreferencesMask` client-area animation
///      bit (`SPI_GETCLIENTAREAANIMATION` backing value, byte 2 bit 1 == 0).
pub fn system_reduced_motion() -> bool {
    if let Ok(raw) = std::env::var("FLUENT_REDUCE_MOTION") {
        if let Some(parsed) = parse_bool_flag(&raw) {
            return parsed;
        }
    }
    platform_reduced_motion()
}

fn parse_bool_flag(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
fn platform_reduced_motion() -> bool {
    if let Ok(gtk) = std::env::var("GTK_ENABLE_ANIMATIONS") {
        if let Some(enabled) = parse_bool_flag(&gtk) {
            return !enabled;
        }
    }
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        return false;
    }
    // XDG Desktop Portal `org.freedesktop.appearance` `reduced-motion`:
    // 0 = no preference, 1 = reduced motion.
    if let Ok(output) = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.ReadOne",
            "org.freedesktop.appearance",
            "reduced-motion",
        ])
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if let Some(reduced) = parse_portal_reduced_motion(&stdout) {
                return reduced;
            }
        }
    }
    if let Ok(output) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if let Some(enabled) = parse_bool_flag(&stdout) {
                return !enabled;
            }
        }
    }
    false
}

#[cfg(target_os = "windows")]
fn platform_reduced_motion() -> bool {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    // 1. Check `MinAnimate` ("0" when window animations are disabled).
    if let Ok(output) = std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Control Panel\Desktop\WindowMetrics",
            "/v",
            "MinAnimate",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if parse_reg_min_animate_disabled(&stdout) == Some(true) {
                return true;
            }
        }
    }

    // 2. Check `UserPreferencesMask` (byte 2 bit 0x02 backs `SPI_GETCLIENTAREAANIMATION`,
    //    toggled by Windows Settings -> Accessibility -> Visual effects -> Animation effects).
    if let Ok(output) = std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Control Panel\Desktop",
            "/v",
            "UserPreferencesMask",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if let Some(reduced) = parse_reg_user_preferences_reduced_motion(&stdout) {
                return reduced;
            }
        }
    }

    false
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn platform_reduced_motion() -> bool {
    false
}

#[cfg(any(target_os = "linux", test))]
fn parse_portal_reduced_motion(stdout: &str) -> Option<bool> {
    // gdbus ReadOne returns e.g. `(<uint32 1>,)` or `(<uint32 0>,)`.
    let after = stdout.split("uint32 ").nth(1)?;
    let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    let val: u32 = digits.parse().ok()?;
    Some(val >= 1)
}

#[cfg(any(target_os = "windows", test))]
fn parse_reg_min_animate_disabled(stdout: &str) -> Option<bool> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("MinAnimate") {
            let val = trimmed.split_whitespace().last()?;
            return Some(val == "0");
        }
    }
    None
}

#[cfg(any(target_os = "windows", test))]
fn parse_reg_user_preferences_reduced_motion(stdout: &str) -> Option<bool> {
    // reg query formats REG_BINARY as e.g. `UserPreferencesMask    REG_BINARY    9E1E078012000000`
    // Byte 2 (hex chars 4..6) bit 0x02 is SPI_GETCLIENTAREAANIMATION (1 = enabled, 0 = disabled).
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("UserPreferencesMask") {
            let hex_blob = trimmed.split_whitespace().last()?;
            if hex_blob.len() >= 6 {
                let byte2 = u8::from_str_radix(&hex_blob[4..6], 16).ok()?;
                return Some((byte2 & 0x02) == 0);
            }
        }
    }
    None
}

/// Public API item.
pub fn popup_motion_surface(
    id: impl Into<ElementId>,
    exiting: bool,
    motion: MotionTokens,
    child: impl IntoElement + 'static,
) -> AnyElement {
    let duration = if exiting {
        motion.popup_exit_duration()
    } else {
        motion.popup_enter_duration()
    };
    if duration.is_zero() {
        return div()
            .opacity(if exiting { 0.0 } else { 1.0 })
            .child(child)
            .into_any_element();
    }
    let offset = motion.popup_offset;

    div()
        .child(child)
        .with_animation(
            id,
            Animation::new(duration).with_easing(ease_out_quint()),
            move |surface, delta| {
                let opacity = if exiting { 1.0 - delta } else { delta }.clamp(0.0, 1.0);
                let y_offset = if exiting {
                    offset * delta
                } else {
                    offset * (1.0 - delta)
                };
                // Offset with `top`, not a margin: `anchored` ignores margins when it
                // measures and snaps its child, so a margin would paint outside the
                // snapped bounds for the length of the animation.
                surface.opacity(opacity).relative().top(px(y_offset))
            },
        )
        .into_any_element()
}

/// Slides a toast in from `offset` px below its resting place while fading it in.
pub fn toast_motion_surface(
    id: impl Into<ElementId>,
    motion: MotionTokens,
    child: impl IntoElement + 'static,
) -> AnyElement {
    let duration = motion.normal_duration();
    if duration.is_zero() {
        return div().opacity(1.0).child(child).into_any_element();
    }
    let offset = motion.toast_offset;
    div()
        .child(child)
        .with_animation(
            id,
            Animation::new(duration).with_easing(ease_out_quint()),
            move |surface, delta| {
                surface
                    .opacity(delta.clamp(0.0, 1.0))
                    .relative()
                    .top(px(offset * (1.0 - delta)))
            },
        )
        .into_any_element()
}

/// What [`track_value_change`] found for one render.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueChange {
    /// Where the value was when the change began (the on-screen value if a
    /// previous tween was still running).
    pub from: f32,
    /// The value now.
    pub to: f32,
    /// Zero until the value has changed after first render; then counts the
    /// changes. Put it in the animation id so each change starts a fresh tween.
    pub generation: u64,
}

struct TrackedValue {
    from: f32,
    to: f32,
    generation: u64,
    started: std::time::Instant,
    duration: Duration,
}

/// Remembers `value` under the stable `id` and reports real changes.
///
/// The first render reports `generation == 0` with `from == to`, so callers draw
/// the value with no animation. A later render with a different value starts a
/// new generation whose `from` is the value on screen at that moment.
pub fn track_value_change(
    id: impl Into<ElementId>,
    value: f32,
    duration: Duration,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) -> ValueChange {
    let reduce = duration.is_zero() || cx.reduce_motion();
    let now = cx.background_executor().now();
    let state = window.use_keyed_state(id, cx, |_, _| TrackedValue {
        from: value,
        to: value,
        generation: 0,
        started: now,
        duration,
    });
    state.update(cx, |s, _| {
        if reduce {
            s.from = value;
            s.to = value;
            s.started = now;
            s.duration = duration;
            return ValueChange {
                from: value,
                to: value,
                generation: 0,
            };
        }
        if s.to != value {
            let t = if s.duration.is_zero() {
                1.0
            } else {
                (now.saturating_duration_since(s.started).as_secs_f32() / s.duration.as_secs_f32())
                    .clamp(0.0, 1.0)
            };
            s.from = s.from + (s.to - s.from) * ease_out_quint()(t);
            s.to = value;
            s.generation += 1;
            s.started = now;
            s.duration = duration;
        }
        ValueChange {
            from: s.from,
            to: s.to,
            generation: s.generation,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduced_motion_tokens_zero_transition_durations_and_offsets() {
        let m = MotionTokens::reduced();
        assert!(m.ultra_fast_duration().is_zero());
        assert!(m.fast_duration().is_zero());
        assert!(m.normal_duration().is_zero());
        assert!(m.slow_duration().is_zero());
        assert!(m.ultra_slow_duration().is_zero());
        assert!(m.popup_enter_duration().is_zero());
        assert!(m.popup_exit_duration().is_zero());
        assert_eq!(m.popup_offset, 0.0);
        assert_eq!(m.toast_offset, 0.0);
        assert_eq!(m.popup_scale_delta, 0.0);
    }

    #[test]
    fn theme_motion_reflects_reduced_motion_flag() {
        let normal = crate::Theme::dark();
        assert!(!normal.reduced_motion);
        assert!(!normal.motion().normal_duration().is_zero());
        assert!(!normal.motion().popup_enter_duration().is_zero());

        let reduced = crate::Theme::dark().with_reduced_motion(true);
        assert!(reduced.reduced_motion);
        assert_eq!(reduced.motion(), MotionTokens::reduced());
    }

    #[test]
    fn parses_platform_reduced_motion_outputs() {
        assert_eq!(parse_bool_flag("1"), Some(true));
        assert_eq!(parse_bool_flag("true"), Some(true));
        assert_eq!(parse_bool_flag("0"), Some(false));
        assert_eq!(parse_bool_flag("false"), Some(false));
        assert_eq!(parse_bool_flag("maybe"), None);

        assert_eq!(parse_portal_reduced_motion("(<uint32 1>,)\n"), Some(true));
        assert_eq!(parse_portal_reduced_motion("(<uint32 0>,)\n"), Some(false));
        assert_eq!(parse_portal_reduced_motion("invalid"), None);

        let reg_min_off = "HKEY_CURRENT_USER\\Control Panel\\Desktop\\WindowMetrics\n    MinAnimate    REG_SZ    0\n";
        let reg_min_on = "HKEY_CURRENT_USER\\Control Panel\\Desktop\\WindowMetrics\n    MinAnimate    REG_SZ    1\n";
        assert_eq!(parse_reg_min_animate_disabled(reg_min_off), Some(true));
        assert_eq!(parse_reg_min_animate_disabled(reg_min_on), Some(false));

        // 0x07 has bit 0x02 set (animations enabled -> reduced motion false).
        // 0x05 has bit 0x02 cleared (animations disabled -> reduced motion true).
        let reg_mask_on = "    UserPreferencesMask    REG_BINARY    9E1E078012000000\n";
        let reg_mask_off = "    UserPreferencesMask    REG_BINARY    9E1E058012000000\n";
        assert_eq!(
            parse_reg_user_preferences_reduced_motion(reg_mask_on),
            Some(false)
        );
        assert_eq!(
            parse_reg_user_preferences_reduced_motion(reg_mask_off),
            Some(true)
        );
    }
}
