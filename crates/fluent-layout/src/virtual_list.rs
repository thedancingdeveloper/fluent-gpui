use fluent_primitives::Scrollbar;
use gpui::{
    div, list, px, AnyElement, App, ElementId, IntoElement, ListAlignment, ListSizingBehavior,
    ListState, ParentElement as _, RenderOnce, Styled as _, Window,
};

type RowBuilder = Box<dyn FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static>;

/// Default extra space rendered above and below the viewport.
pub const DEFAULT_OVERSCAN: f32 = 96.0;

struct VirtualListState {
    list: ListState,
    count: usize,
    revealed: Option<usize>,
    /// The first layout discards size hints, so the estimate is applied again
    /// once the list has a viewport. Capped so a 0px-height hidden list never
    /// spins animation frames forever.
    hinted: bool,
    settle_attempts: u8,
}

const MAX_SETTLE_ATTEMPTS: u8 = 2;

/// A lazily rendered vertical list over an item count and a row builder.
///
/// Only the rows that intersect the viewport, plus the `overscan` band above
/// and below it, are built. Rows may have different heights: each built row is
/// measured, and `row_height` is only the estimate used for rows not built yet
/// (it sizes the scroll range). Scroll position is kept across frames by the
/// element id.
#[derive(IntoElement)]
pub struct VirtualList {
    id: ElementId,
    count: usize,
    build_row: RowBuilder,
    estimated_row_height: f32,
    overscan: f32,
    reveal: Option<usize>,
    scrollbar: bool,
    sizing_behavior: ListSizingBehavior,
}

impl VirtualList {
    /// Public API item.
    pub fn new(
        id: impl Into<ElementId>,
        count: usize,
        build_row: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            count,
            build_row: Box::new(build_row),
            estimated_row_height: 32.0,
            overscan: DEFAULT_OVERSCAN,
            reveal: None,
            scrollbar: false,
            sizing_behavior: ListSizingBehavior::Auto,
        }
    }

    /// Controls whether the list fills a definite parent height (`Auto`, the
    /// default) or infers its height from its rows (`Infer`, clamped to the
    /// parent's available height when bounded).
    pub fn sizing_behavior(mut self, behavior: ListSizingBehavior) -> Self {
        self.sizing_behavior = behavior;
        self
    }

    /// When `true`, sizes the list from its items (clamped to any definite
    /// parent height) so it does not collapse to `0px` inside an auto-height
    /// container.
    pub fn infer_height(mut self, infer: bool) -> Self {
        self.sizing_behavior = if infer {
            ListSizingBehavior::Infer
        } else {
            ListSizingBehavior::Auto
        };
        self
    }

    /// Height used for rows that have not been built yet. For uniform rows
    /// this is the row height.
    pub fn row_height(mut self, height: f32) -> Self {
        self.estimated_row_height = height.max(1.0);
        self
    }

    /// Extra pixels built above and below the viewport.
    pub fn overscan(mut self, overscan: f32) -> Self {
        self.overscan = overscan.max(0.0);
        self
    }

    /// Shows a Fluent 2 overlay [`Scrollbar`] on the right edge of the list.
    /// The parent must give the list a definite height.
    pub fn scrollbar(mut self, scrollbar: bool) -> Self {
        self.scrollbar = scrollbar;
        self
    }

    /// Scrolls so row `index` is fully visible when this value changes
    /// between frames (for example after keyboard navigation).
    pub fn reveal(mut self, index: Option<usize>) -> Self {
        self.reveal = index;
        self
    }
}

impl RenderOnce for VirtualList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (count, estimate, overscan, sizing) = (
            self.count,
            self.estimated_row_height,
            self.overscan,
            self.sizing_behavior,
        );
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            let list = ListState::new(count, ListAlignment::Top, px(overscan));
            list.reset_with_uniform_height(count, px(estimate));
            VirtualListState {
                list,
                count,
                revealed: None,
                hinted: false,
                settle_attempts: 0,
            }
        });
        let (list_state, settling) = state.update(cx, |state, _| {
            if state.count != count {
                state.list.reset_with_uniform_height(count, px(estimate));
                state.count = count;
                state.revealed = None;
                state.settle_attempts = 0;
            }
            if !state.hinted && state.list.viewport_bounds().size.height > px(0.) {
                state.list.reset_with_uniform_height(count, px(estimate));
                state.hinted = true;
            }
            // Scroll positions are only meaningful once estimates are in place.
            if state.hinted && self.reveal != state.revealed {
                if let Some(ix) = self.reveal.filter(|ix| *ix < count) {
                    state.list.scroll_to_reveal_item(ix);
                }
                state.revealed = self.reveal;
            }
            let need_settle =
                !state.hinted && count > 0 && state.settle_attempts < MAX_SETTLE_ATTEMPTS;
            if need_settle {
                state.settle_attempts += 1;
            }
            (state.list.clone(), need_settle)
        });
        if settling {
            window.request_animation_frame();
        }
        let rows = match sizing {
            ListSizingBehavior::Auto => list(list_state.clone(), self.build_row)
                .with_sizing_behavior(ListSizingBehavior::Auto)
                .size_full(),
            ListSizingBehavior::Infer => list(list_state.clone(), self.build_row)
                .with_sizing_behavior(ListSizingBehavior::Infer)
                .w_full(),
        };
        if !self.scrollbar {
            return rows.into_any_element();
        }
        let mut wrapper = div().relative().w_full();
        wrapper = match sizing {
            ListSizingBehavior::Auto => wrapper.h_full(),
            ListSizingBehavior::Infer => wrapper.max_h_full(),
        };
        wrapper
            .child(rows)
            .child(Scrollbar::new((self.id, "scrollbar"), list_state))
            .into_any_element()
    }
}
