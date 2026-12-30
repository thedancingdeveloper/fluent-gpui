use gpui_macros::Render;

#[derive(Render)]
struct Element;

fn main() {
    fn assert_render<T: gpui::Render>(_: T) {}
    assert_render(Element);
}
