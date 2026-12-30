#![deny(unfulfilled_lint_expectations)]
#![expect(
    deprecated,
    reason = "verify the deprecated derive still implements WindowContext"
)]

use gpui::prelude::VisualContext;

#[derive(gpui::AppContext, VisualContext)]
struct Legacy<'a> {
    #[app]
    app: &'a mut gpui::App,
    #[window]
    window: &'a mut gpui::Window,
}

fn needs_window<C: gpui::WindowContext>() {}

fn needs_visual<C: gpui::VisualContext>() {
    needs_window::<C>();
}

fn main() {
    needs_visual::<Legacy<'_>>();
}
