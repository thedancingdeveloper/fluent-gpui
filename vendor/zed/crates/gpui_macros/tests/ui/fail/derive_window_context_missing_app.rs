#[derive(gpui::WindowContext)]
struct MissingApp<'a> {
    app: &'a mut gpui::App,
    #[window]
    window: &'a mut gpui::Window,
}

fn main() {}
