use gpui::{FontFeatureTag, FontFeatures, Styled};

/// Extension trait that adds typography helpers on top of GPUI's `Styled`.
///
/// Implemented blanket-style for every `Styled` element, so any `div()` /
/// `Label` / `Button` chain can call `.tabular_nums()` etc. without an
/// explicit `use`.
pub trait FluentTextExt: Styled + Sized {
    /// Enable the `tnum` OpenType feature on this element and its children —
    /// digits render at uniform widths so things like "78%" / "12:43" don't
    /// jiggle horizontally as the values change. Idempotent: calling twice
    /// only sets the feature once.
    fn tabular_nums(mut self) -> Self {
        let style = self.text_style();
        const TNUM: FontFeatureTag = FontFeatureTag::expect_valid(*b"tnum");
        let mut features = style
            .font_features
            .as_ref()
            .map(|f| f.tag_value_list().to_vec())
            .unwrap_or_default();
        if !features.iter().any(|(tag, _)| *tag == TNUM) {
            features.push((TNUM, 1));
        }
        style.font_features = Some(FontFeatures::new(features));
        self
    }
}

impl<T: Styled> FluentTextExt for T {}
