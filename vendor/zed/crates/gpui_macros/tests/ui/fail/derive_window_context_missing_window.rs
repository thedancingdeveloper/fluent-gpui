#[derive(gpui::WindowContext)]
struct MissingWindow<'a> {
    #[app]
    app: &'a mut gpui::App,
    window: &'a mut gpui::Window,
}

fn main() {}
