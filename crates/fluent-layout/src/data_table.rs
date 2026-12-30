use fluent_core::TextRampExt;
use std::sync::Arc;

use crate::{
    data_status::{status_block, DataStatusKind},
    virtual_list::VirtualList,
};
use fluent_core::{ThemeProvider as _, TruncateExt as _};
use fluent_primitives::FluentFocus as _;
use gpui::{
    div, prelude::*, px, AnyElement, App, ClickEvent, ElementId, Hsla, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, Pixels, Point, RenderOnce, Role, SharedString, Window,
};

type CellRenderer = Arc<dyn Fn(&mut Window, &mut App) -> AnyElement + 'static>;
type RowClickHandler = Arc<dyn Fn(SharedString, &ClickEvent, &mut Window, &mut App) + 'static>;
type RowSelectHandler = Arc<dyn Fn(SharedString, &mut Window, &mut App) + 'static>;
type RowContextMenuHandler =
    Arc<dyn Fn(SharedString, &MouseDownEvent, &mut Window, &mut App) + 'static>;
type HeaderContextMenuHandler = Arc<dyn Fn(Point<Pixels>, &mut Window, &mut App) + 'static>;
type ColumnResizeHandler = Arc<dyn Fn(SharedString, f32, &mut Window, &mut App) + 'static>;
type SortHandler =
    Arc<dyn Fn(SharedString, DataSortDirection, &ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Public API item.
pub enum DataSortDirection {
    /// Public API item.
    Ascending,
    /// Public API item.
    Descending,
}

impl DataSortDirection {
    /// Public API item.
    pub fn toggle(self) -> Self {
        match self {
            Self::Ascending => Self::Descending,
            Self::Descending => Self::Ascending,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Public API item.
pub enum DataCellAlign {
    #[default]
    /// Public API item.
    Start,
    /// Public API item.
    Center,
    /// Public API item.
    End,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Public API item.
pub enum DataSortKind {
    #[default]
    /// Public API item.
    Text,
    /// Public API item.
    Number,
}

#[derive(Clone)]
/// Public API item.
pub struct DataCell {
    /// Public API item.
    pub text: SharedString,
    /// Public API item.
    pub align: Option<DataCellAlign>,
    render: Option<CellRenderer>,
}

impl std::fmt::Debug for DataCell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataCell")
            .field("text", &self.text)
            .field("align", &self.align)
            .field("has_custom_element", &self.render.is_some())
            .finish()
    }
}

impl DataCell {
    /// Public API item.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            align: None,
            render: None,
        }
    }

    /// Public API item.
    pub fn align(mut self, align: DataCellAlign) -> Self {
        self.align = Some(align);
        self
    }

    /// Render a custom element inside this cell (for example a progress bar,
    /// status badge, or icon + label). [`Self::text`] is still used as the
    /// cell's accessible label and for `DataTable`'s built-in text sorting.
    pub fn element(
        mut self,
        render: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render = Some(Arc::new(render));
        self
    }
}

impl From<&'static str> for DataCell {
    fn from(value: &'static str) -> Self {
        Self::new(value)
    }
}

impl From<String> for DataCell {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<SharedString> for DataCell {
    fn from(value: SharedString) -> Self {
        Self::new(value)
    }
}

#[derive(Clone, Debug)]
/// Public API item.
pub enum DataTableState {
    /// Public API item.
    Ready,
    /// Public API item.
    Loading(SharedString),
    /// Public API item.
    Empty(SharedString),
    /// Rows exist but the active filter hides them all.
    NoResults(SharedString),
    /// Public API item.
    Error(SharedString),
}

#[derive(Clone, Debug)]
/// Public API item.
pub struct DataColumn {
    /// Public API item.
    pub id: SharedString,
    /// Public API item.
    pub title: SharedString,
    /// Public API item.
    pub width: Option<f32>,
    /// When `true`, this column flex-grows to fill remaining table width with
    /// [`Self::width`] as its minimum width.
    pub fill: bool,
    /// Public API item.
    pub sortable: bool,
    /// Public API item.
    pub align: DataCellAlign,
    /// Public API item.
    pub sort_kind: DataSortKind,
}

impl DataColumn {
    /// Public API item.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            width: None,
            fill: false,
            sortable: false,
            align: DataCellAlign::Start,
            sort_kind: DataSortKind::Text,
        }
    }

    /// Public API item.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.clamp(48.0, 600.0));
        self
    }

    /// Lets this column grow (`flex_1`) to fill remaining table width, using
    /// [`Self::width`] (or 120px) as its minimum width.
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }

    /// Public API item.
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /// Public API item.
    pub fn align(mut self, align: DataCellAlign) -> Self {
        self.align = align;
        self
    }

    /// Public API item.
    pub fn sort_kind(mut self, kind: DataSortKind) -> Self {
        self.sort_kind = kind;
        self
    }
}

#[derive(Clone, Debug)]
/// Public API item.
pub struct DataRow {
    /// Public API item.
    pub id: SharedString,
    /// Public API item.
    pub cells: Vec<DataCell>,
    /// Optional accessible name for this row. Defaults to joining non-empty cell texts.
    pub aria_label: Option<SharedString>,
}

impl DataRow {
    /// Public API item.
    pub fn new(
        id: impl Into<SharedString>,
        cells: impl IntoIterator<Item = impl Into<DataCell>>,
    ) -> Self {
        Self {
            id: id.into(),
            cells: cells.into_iter().map(Into::into).collect(),
            aria_label: None,
        }
    }

    /// Sets the accessible name announced by assistive technology for this row.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
}

fn default_row_aria_label(row: &DataRow, idx: usize) -> SharedString {
    let joined: Vec<&str> = row
        .cells
        .iter()
        .map(|cell| cell.text.trim())
        .filter(|text| !text.is_empty())
        .collect();
    if joined.is_empty() {
        SharedString::from(format!("Row {}", idx + 1))
    } else {
        SharedString::from(joined.join(", "))
    }
}

/// A simple Fluent-style data table for dense business-app lists.
///
/// ```no_run
/// use fluent_layout::{DataColumn, DataRow, DataTable};
///
/// let table = DataTable::new()
///     .column(DataColumn::new("name", "Name").width(200.0).sortable(true))
///     .column(DataColumn::new("host", "Host"))
///     .row(DataRow::new("1", ["Build server", "10.0.0.5"]))
///     .row(DataRow::new("2", ["Gateway", "10.0.0.1"]))
///     .selected("1")
///     .empty_message("No connections")
///     .on_row_select(|id, _window, _cx| println!("selected row {id}"));
/// ```
#[allow(clippy::type_complexity)]
#[derive(IntoElement)]
pub struct DataTable {
    id: ElementId,
    aria_label: Option<SharedString>,
    columns: Vec<DataColumn>,
    rows: Vec<DataRow>,
    state: DataTableState,
    empty_message: Option<SharedString>,
    selected_id: Option<SharedString>,
    selected_ids: Vec<SharedString>,
    borderless: bool,
    compact: bool,
    striped: bool,
    on_header_context_menu: Option<HeaderContextMenuHandler>,
    sort: Option<(SharedString, DataSortDirection)>,
    max_body_height: Option<f32>,
    fill_height: bool,
    on_row_click: Option<RowClickHandler>,
    on_row_select: Option<RowSelectHandler>,
    on_row_extend: Option<RowSelectHandler>,
    on_row_context_menu: Option<RowContextMenuHandler>,
    on_column_resize: Option<ColumnResizeHandler>,
    on_sort: Option<SortHandler>,
}

/// Row height of a [`DataTable::compact`] desktop grid, in logical pixels.
pub const COMPACT_ROW_HEIGHT: f32 = 26.0;

/// Width of the leading accent bar on selected rows.
const SELECTION_BAR_WIDTH: f32 = 2.0;

/// Background of a body row: an accent wash when selected (softer when the
/// grid is unfocused), a faint tint on odd rows when striped, else `surface`.
fn row_background(
    colors: &fluent_core::ColorScheme,
    selected: bool,
    focused: bool,
    striped_odd: bool,
) -> Hsla {
    if selected {
        colors.surface.blend(fluent_core::tint(
            colors.accent,
            if focused { 0.16 } else { 0.10 },
        ))
    } else if striped_odd {
        colors
            .surface
            .blend(fluent_core::tint(colors.on_neutral, 0.03))
    } else {
        colors.surface
    }
}

/// Colour of the leading selection bar: accent when focused, muted otherwise.
fn selection_bar_color(colors: &fluent_core::ColorScheme, focused: bool) -> Hsla {
    if focused {
        colors.accent
    } else {
        fluent_core::tint(colors.accent, 0.55)
    }
}

/// Where a navigation key moves the active row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowMove {
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

/// The row a move from `current` lands on, clamped to `len` rows (`len > 0`).
/// With no active row, forward moves land on the first row and backward moves on the last.
fn move_target(current: Option<usize>, mv: RowMove, page: usize, len: usize) -> usize {
    let last = len - 1;
    let page = page.max(1);
    match (current, mv) {
        (_, RowMove::Home) => 0,
        (_, RowMove::End) => last,
        (None, RowMove::Down | RowMove::PageDown) => 0,
        (None, RowMove::Up | RowMove::PageUp) => last,
        (Some(c), RowMove::Up) => c.saturating_sub(1),
        (Some(c), RowMove::Down) => (c + 1).min(last),
        (Some(c), RowMove::PageUp) => c.saturating_sub(page),
        (Some(c), RowMove::PageDown) => (c + page).min(last),
    }
}

impl DataTable {
    /// Public API item.
    pub fn new() -> Self {
        Self {
            id: "data-table".into(),
            aria_label: None,
            columns: Vec::new(),
            rows: Vec::new(),
            state: DataTableState::Ready,
            empty_message: None,
            selected_id: None,
            selected_ids: Vec::new(),
            borderless: false,
            compact: false,
            striped: false,
            on_header_context_menu: None,
            sort: None,
            max_body_height: None,
            fill_height: false,
            on_row_click: None,
            on_row_select: None,
            on_row_extend: None,
            on_row_context_menu: None,
            on_column_resize: None,
            on_sort: None,
        }
    }

    /// Sets the element id. The table's wrapper, grid, header, focus handle and
    /// column widths are all keyed from it, so give each table that shares a
    /// parent its own id; two with the same id collide in the accessibility tree
    /// and share a Tab stop. Defaults to `"data-table"`.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Sets the accessible name announced by assistive technology for this grid.
    /// Defaults to `"Data table"`.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Public API item.
    pub fn column(mut self, column: DataColumn) -> Self {
        self.columns.push(column);
        self
    }

    /// Public API item.
    pub fn columns(mut self, columns: impl IntoIterator<Item = DataColumn>) -> Self {
        self.columns = columns.into_iter().collect();
        self
    }

    /// Public API item.
    pub fn row(mut self, row: DataRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Public API item.
    pub fn rows(mut self, rows: impl IntoIterator<Item = DataRow>) -> Self {
        self.rows = rows.into_iter().collect();
        self
    }

    /// Public API item.
    pub fn state(mut self, state: DataTableState) -> Self {
        self.state = state;
        self
    }

    /// Public API item.
    pub fn loading(mut self, message: impl Into<SharedString>) -> Self {
        self.state = DataTableState::Loading(message.into());
        self
    }

    /// Sets the copy shown when the table is [`DataTableState::Ready`] but has
    /// no rows (defaults to `"No rows"`). It does not change the state, so a
    /// table with rows still shows them; use
    /// `.state(DataTableState::Empty(..))` to force the empty state.
    pub fn empty_message(mut self, message: impl Into<SharedString>) -> Self {
        self.empty_message = Some(message.into());
        self
    }

    /// Public API item.
    pub fn no_results_message(mut self, message: impl Into<SharedString>) -> Self {
        self.state = DataTableState::NoResults(message.into());
        self
    }

    /// Public API item.
    pub fn error_message(mut self, message: impl Into<SharedString>) -> Self {
        self.state = DataTableState::Error(message.into());
        self
    }

    /// Public API item.
    pub fn selected(mut self, id: impl Into<SharedString>) -> Self {
        self.selected_id = Some(id.into());
        self
    }

    /// Highlights every row whose id is in `ids` (multi-selection, e.g. after
    /// Ctrl+A or Shift/Ctrl-click). Combines with [`Self::selected`], which
    /// stays the active row for keyboard navigation.
    pub fn selected_ids(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.selected_ids = ids.into_iter().map(Into::into).collect();
        self
    }

    /// Omits the outer border and corner radius so the table sits flush,
    /// edge to edge, inside a split pane.
    pub fn borderless(mut self, borderless: bool) -> Self {
        self.borderless = borderless;
        self
    }

    /// Dense desktop rows ([`COMPACT_ROW_HEIGHT`], 26px) regardless of the
    /// theme's row density.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Subtle alternating tint on odd, unselected rows.
    pub fn striped(mut self, striped: bool) -> Self {
        self.striped = striped;
        self
    }

    /// Called when the user right-clicks the header row, with the click
    /// position, so callers can show a column-visibility menu.
    pub fn on_header_context_menu(
        mut self,
        handler: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_header_context_menu = Some(Arc::new(handler));
        self
    }

    /// Public API item.
    pub fn sort(
        mut self,
        column_id: impl Into<SharedString>,
        direction: DataSortDirection,
    ) -> Self {
        self.sort = Some((column_id.into(), direction));
        self
    }

    /// Public API item.
    pub fn max_body_height(mut self, height: f32) -> Self {
        self.max_body_height = Some(height);
        self
    }

    /// Stretch the table to fill a definite-height or `flex_1` parent even when
    /// it has few rows or is empty/loading. Ignored when `max_body_height` is set.
    pub fn fill_height(mut self, fill: bool) -> Self {
        self.fill_height = fill;
        self
    }

    /// Public API item.
    pub fn on_row_click(
        mut self,
        f: impl Fn(SharedString, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_click = Some(Arc::new(f));
        self
    }

    /// Public API item.
    pub fn on_row_select(
        mut self,
        f: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_select = Some(Arc::new(f));
        self
    }

    /// Called with the new active row when Shift+navigation or Shift+Space extends the selection.
    pub fn on_row_extend(
        mut self,
        f: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_extend = Some(Arc::new(f));
        self
    }

    /// Called when the user right-clicks a row, with the row's id and mouse event.
    pub fn on_row_context_menu(
        mut self,
        f: impl Fn(SharedString, &MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_context_menu = Some(Arc::new(f));
        self
    }

    /// Called when a column is resized via its header handle, with the column id and new width.
    pub fn on_column_resize(
        mut self,
        f: impl Fn(SharedString, f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_column_resize = Some(Arc::new(f));
        self
    }

    /// Public API item.
    pub fn on_sort(
        mut self,
        f: impl Fn(SharedString, DataSortDirection, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_sort = Some(Arc::new(f));
        self
    }
}

impl Default for DataTable {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for DataTable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let default_widths: Vec<f32> = self
            .columns
            .iter()
            .map(|column| column.width.unwrap_or(120.0).clamp(48.0, 600.0))
            .collect();
        let widths = window.use_keyed_state((self.id.clone(), "widths"), cx, |_, _| {
            default_widths.clone()
        });
        let current_widths = widths.update(cx, |saved, _| {
            if saved.len() != default_widths.len() {
                *saved = default_widths.clone();
            }
            saved.clone()
        });
        // The grid is one Tab stop; the active row is tracked by the selection.
        let focus = crate::roving::container_handle(window, cx, &self.id);
        let ring = fluent_primitives::is_keyboard_focused(&focus, window);
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let spacing = theme.spacing;
        let typography = theme.typography;
        let components = theme.components;
        let sorted_column_index = self.sort.as_ref().and_then(|(column_id, _)| {
            self.columns
                .iter()
                .position(|column| column.id == *column_id)
        });
        let mut rows = self.rows;

        if let (Some(col_idx), Some((_, direction))) = (sorted_column_index, self.sort.as_ref()) {
            let sort_kind = self
                .columns
                .get(col_idx)
                .map(|column| column.sort_kind)
                .unwrap_or_default();
            rows.sort_by(|a, b| {
                let left = a
                    .cells
                    .get(col_idx)
                    .map(|s| s.text.to_string())
                    .unwrap_or_default();
                let right = b
                    .cells
                    .get(col_idx)
                    .map(|s| s.text.to_string())
                    .unwrap_or_default();
                let ordering = match sort_kind {
                    DataSortKind::Text => left.cmp(&right),
                    DataSortKind::Number => {
                        let left = left.parse::<f64>().unwrap_or(f64::NAN);
                        let right = right.parse::<f64>().unwrap_or(f64::NAN);
                        left.partial_cmp(&right)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    }
                };
                match direction {
                    DataSortDirection::Ascending => ordering,
                    DataSortDirection::Descending => ordering.reverse(),
                }
            });
        }

        let row_ids: Vec<SharedString> = rows.iter().map(|row| row.id.clone()).collect();
        let selected_index = self
            .selected_id
            .as_ref()
            .and_then(|id| row_ids.iter().position(|row_id| row_id == id));
        let on_row_select = self.on_row_select.clone();
        let on_row_activate = self.on_row_click.clone();
        let on_row_extend = self.on_row_extend.clone();
        let key_row_ids = row_ids.clone();

        let debug_id = self.id.to_string();
        let mut root = div()
            .id((self.id.clone(), "grid"))
            .debug_selector(move || debug_id)
            .role(Role::Grid)
            .aria_label(
                self.aria_label
                    .unwrap_or_else(|| SharedString::from("Data table")),
            )
            .aria_row_count(rows.len() + 1)
            .aria_column_count(self.columns.len())
            .track_focus(&focus)
            .fluent_tab_stop(0)
            .key_context("DataTable")
            .on_key_down(move |ev: &KeyDownEvent, window, app| {
                if key_row_ids.is_empty() {
                    return;
                }
                let key = ev.keystroke.key.as_str();
                let mv = match key {
                    "up" => Some(RowMove::Up),
                    "down" => Some(RowMove::Down),
                    "home" => Some(RowMove::Home),
                    "end" => Some(RowMove::End),
                    "pageup" => Some(RowMove::PageUp),
                    "pagedown" => Some(RowMove::PageDown),
                    _ => None,
                };
                let extend = ev.keystroke.modifiers.shift;
                let handler = if extend {
                    &on_row_extend
                } else {
                    &on_row_select
                };
                if let Some(mv) = mv {
                    let next = move_target(selected_index, mv, 10, key_row_ids.len());
                    if let Some(handler) = handler {
                        handler(key_row_ids[next].clone(), window, app);
                    }
                    app.stop_propagation();
                    return;
                }
                match key {
                    "space" => {
                        if let (Some(handler), Some(current)) = (handler, selected_index) {
                            handler(key_row_ids[current].clone(), window, app);
                        } else if let Some(handler) = handler {
                            handler(key_row_ids[0].clone(), window, app);
                        }
                        app.stop_propagation();
                    }
                    "enter" | "return" => {
                        let current = selected_index.unwrap_or(0).min(key_row_ids.len() - 1);
                        if let Some(handler) = &on_row_activate {
                            let ev = ClickEvent::default();
                            handler(key_row_ids[current].clone(), &ev, window, app);
                        }
                        app.stop_propagation();
                    }
                    _ => {}
                }
            })
            .flex()
            .flex_col()
            .w_full()
            .when(self.fill_height && self.max_body_height.is_none(), |d| {
                d.h_full()
            })
            .when(!(self.fill_height && self.max_body_height.is_none()), |d| {
                d.max_h_full()
            })
            .min_h_0()
            .when(!self.borderless, |d| {
                d.border_1()
                    .border_color(colors.stroke_neutral_subtle)
                    .rounded(px(theme.radii.md))
            })
            .overflow_hidden();

        let mut header = div()
            .id((self.id.clone(), "data-header-row"))
            .role(Role::Row)
            .aria_label("Header")
            .aria_row_index(1)
            .flex()
            .flex_row()
            .w_full()
            .flex_none()
            .h(px(components.content_tab_strip_height))
            .bg(colors.surface_dim)
            .border_b_1()
            .border_color(colors.stroke_neutral_subtle);
        if let Some(handler) = self.on_header_context_menu.clone() {
            header = header.on_mouse_down(MouseButton::Right, move |ev, win, app| {
                handler(ev.position, win, app);
            });
        }

        for (col_idx, column) in self.columns.iter().enumerate() {
            let active_sort = sorted_column_index == Some(col_idx);
            let next_direction = self
                .sort
                .as_ref()
                .filter(|_| active_sort)
                .map(|(_, direction)| direction.toggle())
                .unwrap_or(DataSortDirection::Ascending);
            let mut label = div()
                .flex_1()
                .min_w_0()
                .truncate_label()
                .child(column.title.clone());
            if active_sort {
                let arrow = match self.sort.as_ref().map(|(_, direction)| *direction) {
                    Some(DataSortDirection::Ascending) => " ↑",
                    Some(DataSortDirection::Descending) => " ↓",
                    None => "",
                };
                label = label.child(arrow);
            }

            let resize_widths = widths.clone();
            let key_resize_widths = resize_widths.clone();
            let resize_index = col_idx;
            let click_resize_cb = self.on_column_resize.clone();
            let key_resize_cb = self.on_column_resize.clone();
            let click_col_id = column.id.clone();
            let key_col_id = column.id.clone();
            let resize_handle = div()
                .id(("data-column-resize", col_idx as u64))
                .debug_selector(move || format!("data-column-resize-{col_idx}"))
                .w(px(6.0))
                .h_full()
                .flex_none()
                .cursor_pointer()
                .on_click(move |_, win, cx| {
                    cx.stop_propagation();
                    let updated = key_resize_widths.update(cx, |widths, cx| {
                        if let Some(width) = widths.get_mut(resize_index) {
                            *width = (*width + 8.0).clamp(48.0, 600.0);
                            cx.notify();
                            Some(*width)
                        } else {
                            None
                        }
                    });
                    if let (Some(cb), Some(width)) = (click_resize_cb.as_ref(), updated) {
                        cb(click_col_id.clone(), width, win, cx);
                    }
                })
                .on_key_down(move |ev, win, cx| {
                    let delta = match ev.keystroke.key.as_str() {
                        "left" => -8.0,
                        "right" => 8.0,
                        _ => return,
                    };
                    let updated = resize_widths.update(cx, |widths, cx| {
                        if let Some(width) = widths.get_mut(resize_index) {
                            *width = (*width + delta).clamp(48.0, 600.0);
                            cx.notify();
                            Some(*width)
                        } else {
                            None
                        }
                    });
                    if let (Some(cb), Some(width)) = (key_resize_cb.as_ref(), updated) {
                        cb(key_col_id.clone(), width, win, cx);
                    }
                });
            let mut cell = div()
                .id(("data-header", col_idx as u64))
                .debug_selector(move || format!("data-header-{col_idx}"))
                .role(Role::ColumnHeader)
                .aria_label(column.title.clone())
                .aria_column_index(col_idx + 1)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(spacing.xs))
                .px(px(spacing.md))
                .text_ramp(&typography.caption)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(colors.on_subtle)
                .border_r_1()
                .border_color(colors.stroke_neutral_subtle)
                .child(label)
                .child(resize_handle);
            if column.sortable {
                if let Some(on_sort) = self.on_sort.clone() {
                    let column_id = column.id.clone();
                    cell = cell
                        .cursor_pointer()
                        .hover({
                            let hover = colors.neutral_hover;
                            move |s| s.bg(hover)
                        })
                        .on_click(move |ev, win, app| {
                            on_sort(column_id.clone(), next_direction, ev, win, app)
                        });
                }
            }
            let width = current_widths.get(col_idx).copied().unwrap_or(120.0);
            cell = if column.fill {
                cell.flex_1().min_w(px(width))
            } else {
                cell.w(px(width)).flex_none()
            };
            header = header.child(cell);
        }

        root = root.child(header);

        let status = match &self.state {
            DataTableState::Loading(m) => Some((DataStatusKind::Loading, m.clone())),
            DataTableState::Empty(m) => Some((DataStatusKind::Empty, m.clone())),
            DataTableState::NoResults(m) => Some((DataStatusKind::NoResults, m.clone())),
            DataTableState::Error(m) => Some((DataStatusKind::Error, m.clone())),
            DataTableState::Ready if rows.is_empty() => Some((
                DataStatusKind::Empty,
                self.empty_message
                    .clone()
                    .unwrap_or_else(|| "No rows".into()),
            )),
            DataTableState::Ready => None,
        };
        if let Some((kind, message)) = status {
            return root.child(status_block("data-table-status", kind, message, cx));
        }

        let count = rows.len();
        let columns = self.columns.clone();
        let selected_id = self.selected_id.clone();
        let selected_ids = self.selected_ids.clone();
        let striped = self.striped;
        let focused = focus.contains_focused(window, cx);
        let on_row_click = self.on_row_click.clone();
        let on_row_context_menu = self.on_row_context_menu.clone();
        let colors_for_rows = colors.clone();
        let spacing_for_rows = spacing;
        let typography_for_rows = typography;
        let row_height = if self.compact {
            COMPACT_ROW_HEIGHT
        } else {
            components.list_item_height
        };
        let build_row = move |idx: usize, window: &mut Window, cx: &mut App| {
            let row = rows[idx].clone();
            let is_selected =
                selected_id.as_ref() == Some(&row.id) || selected_ids.contains(&row.id);
            let row_bg = row_background(
                &colors_for_rows,
                is_selected,
                focused,
                striped && idx % 2 == 1,
            );
            let row_id = row.id.clone();
            let row_label = row
                .aria_label
                .clone()
                .unwrap_or_else(|| default_row_aria_label(&row, idx));
            let mut row_el = div()
                .id(("data-row", idx as u64))
                .debug_selector(move || format!("data-row-{idx}"))
                .role(Role::Row)
                .aria_label(row_label)
                .aria_row_index(idx + 2)
                .aria_selected(is_selected)
                .flex()
                .flex_row()
                .relative()
                .w_full()
                .min_h(px(row_height))
                .bg(row_bg)
                .border_b_1()
                .border_color(colors_for_rows.stroke_neutral_subtle);
            if is_selected {
                row_el = row_el.child(
                    div()
                        .debug_selector(move || format!("data-row-indicator-{idx}"))
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(SELECTION_BAR_WIDTH))
                        .bg(selection_bar_color(&colors_for_rows, focused)),
                );
            }

            if let Some(handler) = on_row_click.clone() {
                let click_row_id = row_id.clone();
                row_el = row_el
                    .cursor_pointer()
                    .hover({
                        let hover = colors_for_rows.neutral_hover;
                        move |s| s.bg(if is_selected { row_bg } else { hover })
                    })
                    .on_click(move |ev, win, app| handler(click_row_id.clone(), ev, win, app));
            }
            if let Some(handler) = on_row_context_menu.clone() {
                let ctx_row_id = row_id.clone();
                row_el = row_el.on_mouse_down(MouseButton::Right, move |ev, win, app| {
                    handler(ctx_row_id.clone(), ev, win, app);
                });
            }

            for (col_idx, column) in columns.iter().enumerate() {
                let data_cell = row
                    .cells
                    .get(col_idx)
                    .cloned()
                    .unwrap_or_else(|| DataCell::new(""));
                let align = data_cell.align.unwrap_or(column.align);
                let cell_content: AnyElement = match data_cell.render.as_ref() {
                    Some(render) => div()
                        .w_full()
                        .min_w_0()
                        .overflow_hidden()
                        .child(render(window, cx))
                        .into_any_element(),
                    None => div()
                        .truncate_label()
                        .child(data_cell.text.clone())
                        .into_any_element(),
                };
                let mut cell = div()
                    .id(("data-cell", (idx * 1000 + col_idx) as u64))
                    .debug_selector(move || format!("data-cell-{idx}-{col_idx}"))
                    .role(Role::Cell)
                    .aria_label(data_cell.text.clone())
                    .aria_column_index(col_idx + 1)
                    .flex()
                    .items_center()
                    .when(align == DataCellAlign::Center, |d| d.justify_center())
                    .when(align == DataCellAlign::End, |d| d.justify_end())
                    .px(px(spacing_for_rows.md))
                    .py(px(spacing_for_rows.xs))
                    .text_ramp(&typography_for_rows.body)
                    .text_color(colors_for_rows.on_neutral)
                    .border_r_1()
                    .border_color(colors_for_rows.stroke_neutral_subtle)
                    .child(cell_content);
                let width = current_widths.get(col_idx).copied().unwrap_or(120.0);
                cell = if column.fill {
                    cell.flex_1().min_w(px(width))
                } else {
                    cell.w(px(width)).flex_none()
                };
                row_el = row_el.child(cell);
            }

            row_el.into_any_element()
        };
        let use_fill = self.fill_height && self.max_body_height.is_none();
        let vlist = VirtualList::new(
            (self.id.clone(), "data-table-virtual-list"),
            count,
            build_row,
        )
        .row_height(row_height)
        .reveal(selected_index)
        .infer_height(!use_fill && self.max_body_height.is_none());
        let mut body = div()
            .id((self.id.clone(), "data-table-body"))
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .overflow_hidden();
        if let Some(height) = self.max_body_height {
            body = body.h(px(height));
        } else if use_fill {
            body = body.flex_1();
        } else {
            body = body.flex_shrink(1.0);
        }
        body = body.child(vlist);
        // The ring goes on an unclipped wrapper: the table itself is
        // `overflow_hidden`, which would cut off a ring drawn on it.
        fluent_primitives::focus_ring(
            div()
                .id(self.id.clone())
                .flex()
                .flex_col()
                .w_full()
                .when(use_fill, |d| d.h_full())
                .when(!use_fill, |d| d.max_h_full())
                .min_h_0()
                .child(root.child(body)),
            ring,
            &colors,
            px(theme.radii.md),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use fluent_test_utils::{open_fluent_test_window, FluentInteractionExt as _};
    use gpui::{Context, Render, TestAppContext};

    use super::*;

    #[test]
    fn move_target_clamps_and_pages() {
        assert_eq!(move_target(Some(0), RowMove::Up, 5, 20), 0);
        assert_eq!(move_target(Some(19), RowMove::Down, 5, 20), 19);
        assert_eq!(move_target(Some(3), RowMove::PageDown, 5, 20), 8);
        assert_eq!(move_target(Some(18), RowMove::PageDown, 5, 20), 19);
        assert_eq!(move_target(Some(3), RowMove::PageUp, 5, 20), 0);
        assert_eq!(move_target(Some(7), RowMove::Home, 5, 20), 0);
        assert_eq!(move_target(Some(7), RowMove::End, 5, 20), 19);
        assert_eq!(move_target(None, RowMove::Down, 5, 20), 0);
        assert_eq!(move_target(None, RowMove::Up, 5, 20), 19);
    }

    #[derive(Default)]
    struct Log {
        selected: Option<SharedString>,
        extended: Vec<SharedString>,
        activated: Vec<SharedString>,
    }

    struct TwoTables;

    impl Render for TwoTables {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let table = |id: &'static str| {
                DataTable::new()
                    .id(id)
                    .column(DataColumn::new("n", "N"))
                    .rows((0..2).map(|i| DataRow::new(format!("r{i}"), [format!("{i}")])))
            };
            div().child(table("table-a")).child(table("table-b"))
        }
    }

    /// Two tables in one view used to share the fixed `data-table` element id
    /// (a11y node, focus handle, column widths) and trip the duplicate
    /// accessibility node id assertion (debug builds); in-process, no real window.
    #[gpui::test]
    fn two_tables_with_distinct_ids_render_in_one_view(cx: &mut TestAppContext) {
        let (_, cx) = open_fluent_test_window(cx, |_, _| TwoTables);
        let snapshot = cx.accessibility_snapshot();
        assert_eq!(
            snapshot.iter().filter(|n| n.starts_with("Grid")).count(),
            2,
            "{snapshot:?}"
        );
    }

    struct Host(Rc<RefCell<Log>>);

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (a, b, c) = (self.0.clone(), self.0.clone(), self.0.clone());
            let selected = self.0.borrow().selected.clone();
            let mut table = DataTable::new()
                .column(DataColumn::new("n", "N"))
                .rows((0..5).map(|i| DataRow::new(format!("r{i}"), [format!("{i}")])))
                .on_row_select(move |id, _, _| a.borrow_mut().selected = Some(id))
                .on_row_extend(move |id, _, _| b.borrow_mut().extended.push(id))
                .on_row_click(move |id, _, _, _| c.borrow_mut().activated.push(id));
            if let Some(id) = selected {
                table = table.selected(id);
            }
            table
        }
    }

    fn selected(log: &Rc<RefCell<Log>>) -> Option<String> {
        log.borrow().selected.as_ref().map(|s| s.to_string())
    }

    #[gpui::test]
    fn keys_move_extend_and_activate(cx: &mut TestAppContext) {
        let log = Rc::new(RefCell::new(Log::default()));
        let (host, cx) = open_fluent_test_window(cx, |_, _| Host(log.clone()));
        // Focus the grid by clicking its (non-sortable) header: body rows span
        // the full width, so a click in the table's centre would hit a row.
        cx.click_selector("data-header-0");
        assert!(log.borrow().activated.is_empty());
        cx.type_keys("down");
        assert_eq!(selected(&log).as_deref(), Some("r0"));
        host.update(cx, |_, cx| cx.notify());
        cx.type_keys("down");
        assert_eq!(selected(&log).as_deref(), Some("r1"));
        cx.type_keys("end");
        assert_eq!(selected(&log).as_deref(), Some("r4"));
        cx.type_keys("home");
        assert_eq!(selected(&log).as_deref(), Some("r0"));
        cx.type_keys("pagedown");
        assert_eq!(selected(&log).as_deref(), Some("r4"));
        cx.type_keys("pageup");
        assert_eq!(selected(&log).as_deref(), Some("r0"));
        cx.type_keys("shift-down");
        assert_eq!(log.borrow().extended, vec![SharedString::from("r1")]);
        cx.type_keys("space");
        assert_eq!(selected(&log).as_deref(), Some("r0"));
        cx.type_keys("enter");
        assert_eq!(log.borrow().activated, vec![SharedString::from("r0")]);
    }

    #[gpui::test]
    fn tab_reaches_the_grid_and_keys_work_without_a_click(cx: &mut TestAppContext) {
        let log = Rc::new(RefCell::new(Log::default()));
        let (_host, cx) = open_fluent_test_window(cx, |_, _| Host(log.clone()));
        crate::roving::test_support::tab(cx, 1);
        cx.type_keys("down");
        assert_eq!(selected(&log).as_deref(), Some("r0"));
    }

    #[gpui::test]
    fn grid_ring_for_keyboard_focus_only(cx: &mut TestAppContext) {
        use crate::roving::test_support::{outer_ring_quads, tab};
        let log = Rc::new(RefCell::new(Log::default()));
        let (_host, cx) = open_fluent_test_window(cx, |_, _| Host(log.clone()));
        assert_eq!(outer_ring_quads(cx), 0, "nothing focused");
        tab(cx, 1);
        cx.type_keys("down"); // a key press switches to keyboard modality
        assert_eq!(outer_ring_quads(cx), 1, "keyboard focus draws the ring");
        cx.click_selector("data-table");
        cx.update(|window, app| window.draw(app));
        assert_eq!(outer_ring_quads(cx), 0, "mouse focus draws no ring");
    }

    /// The table inset 8px in the window, so a ring 2px outside it still lies
    /// inside the window and any clip seen is the table's own.
    struct Padded(gpui::Entity<Host>);

    impl Render for Padded {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            gpui::div().p(gpui::px(8.0)).child(self.0.clone())
        }
    }

    #[gpui::test]
    fn grid_ring_is_not_clipped_by_the_table(cx: &mut TestAppContext) {
        use crate::roving::test_support::{clipped_ring_quads, outer_ring_quads, tab};
        let log = Rc::new(RefCell::new(Log::default()));
        let (_host, cx) =
            open_fluent_test_window(cx, |_, cx| Padded(cx.new(|_| Host(log.clone()))));
        tab(cx, 1);
        cx.type_keys("down");
        assert_eq!(outer_ring_quads(cx), 1);
        let clipped = clipped_ring_quads(cx);
        assert!(clipped.is_empty(), "ring clipped by the table: {clipped:?}");
    }

    /// Host that sorts through `on_sort` and keeps a keyed multi-selection fed by click modifiers.
    struct Model {
        sort: Option<(SharedString, DataSortDirection)>,
        sort_calls: Vec<(SharedString, DataSortDirection)>,
        selection: Vec<SharedString>,
        anchor: Option<SharedString>,
        rows: Vec<(&'static str, &'static str)>,
    }

    struct ModelHost(Rc<RefCell<Model>>);

    impl Render for ModelHost {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let m = self.0.borrow();
            let (sort_model, click_model) = (self.0.clone(), self.0.clone());
            let (sort_entity, click_entity) = (cx.entity(), cx.entity());
            let selected = m.selection.last().cloned();
            let mut table = DataTable::new()
                .columns([
                    DataColumn::new("name", "Name").width(120.0).sortable(true),
                    DataColumn::new("size", "Size")
                        .width(80.0)
                        .sortable(true)
                        .sort_kind(DataSortKind::Number),
                ])
                .rows(
                    m.rows
                        .iter()
                        .map(|(id, size)| DataRow::new(*id, [*id, *size])),
                )
                .on_sort(move |col, dir, _, _, app| {
                    let mut m = sort_model.borrow_mut();
                    m.sort = Some((col.clone(), dir));
                    m.sort_calls.push((col, dir));
                    drop(m);
                    sort_entity.update(app, |_, cx| cx.notify());
                })
                .on_row_click(move |id, ev, _, app| {
                    let mods = ev.modifiers();
                    let mut m = click_model.borrow_mut();
                    if mods.shift {
                        let ids: Vec<SharedString> =
                            m.rows.iter().map(|(i, _)| SharedString::from(*i)).collect();
                        let anchor = m.anchor.clone().unwrap_or_else(|| id.clone());
                        let a = ids.iter().position(|i| *i == anchor).unwrap_or(0);
                        let b = ids.iter().position(|i| *i == id).unwrap_or(0);
                        m.selection = ids[a.min(b)..=a.max(b)].to_vec();
                    } else if mods.control {
                        if let Some(pos) = m.selection.iter().position(|i| *i == id) {
                            m.selection.remove(pos);
                        } else {
                            m.selection.push(id.clone());
                        }
                        m.anchor = Some(id);
                    } else {
                        m.selection = vec![id.clone()];
                        m.anchor = Some(id);
                    }
                    drop(m);
                    click_entity.update(app, |_, cx| cx.notify());
                });
            if let Some((col, dir)) = m.sort.clone() {
                table = table.sort(col, dir);
            }
            if let Some(id) = selected {
                table = table.selected(id);
            }
            table
        }
    }

    fn model() -> Rc<RefCell<Model>> {
        Rc::new(RefCell::new(Model {
            sort: None,
            sort_calls: Vec::new(),
            selection: Vec::new(),
            anchor: None,
            rows: vec![("b", "20"), ("c", "3"), ("a", "100"), ("d", "7")],
        }))
    }

    /// Centre of header column `col` (widths 120, 80) in window coordinates.
    fn header_point(cx: &mut gpui::VisualTestContext, col: usize) -> gpui::Point<gpui::Pixels> {
        let b = cx.selector_bounds("data-table").expect("table painted");
        let x = [60.0, 160.0][col];
        gpui::point(b.origin.x + px(1.0 + x), b.origin.y + px(1.0 + 16.0))
    }

    /// Centre of body row `idx` as laid out (header 32px, rows `list_item_height`).
    fn row_point(cx: &mut gpui::VisualTestContext, idx: usize) -> gpui::Point<gpui::Pixels> {
        let b = cx.selector_bounds("data-table").expect("table painted");
        gpui::point(
            b.origin.x + px(40.0),
            b.origin.y + px(1.0 + 32.0 + 32.0 * idx as f32 + 16.0),
        )
    }

    #[gpui::test]
    fn header_click_sorts_ascending_then_descending(cx: &mut TestAppContext) {
        let m = model();
        let (_host, cx) = open_fluent_test_window(cx, |_, _| ModelHost(m.clone()));
        let p = header_point(cx, 0);
        cx.click_at(p, gpui::MouseButton::Left, gpui::Modifiers::none());
        cx.click_at(p, gpui::MouseButton::Left, gpui::Modifiers::none());
        let other = header_point(cx, 1);
        cx.click_at(other, gpui::MouseButton::Left, gpui::Modifiers::none());
        let calls = m.borrow().sort_calls.clone();
        assert_eq!(
            calls,
            vec![
                (SharedString::from("name"), DataSortDirection::Ascending),
                (SharedString::from("name"), DataSortDirection::Descending),
                (SharedString::from("size"), DataSortDirection::Ascending),
            ]
        );
    }

    #[gpui::test]
    fn sorted_rows_follow_column_order(cx: &mut TestAppContext) {
        let m = model();
        let (_host, cx) = open_fluent_test_window(cx, |_, _| ModelHost(m.clone()));
        // Numeric ascending on size: c(3) d(7) b(20) a(100). Click the first row.
        let p = header_point(cx, 1);
        cx.click_at(p, gpui::MouseButton::Left, gpui::Modifiers::none());
        let p = row_point(cx, 0);
        cx.click_at(p, gpui::MouseButton::Left, gpui::Modifiers::none());
        assert_eq!(m.borrow().selection, vec![SharedString::from("c")]);
        // Descending flips it: a(100) first.
        let p = header_point(cx, 1);
        cx.click_at(p, gpui::MouseButton::Left, gpui::Modifiers::none());
        let p = row_point(cx, 0);
        cx.click_at(p, gpui::MouseButton::Left, gpui::Modifiers::none());
        assert_eq!(m.borrow().selection, vec![SharedString::from("a")]);
    }

    #[gpui::test]
    fn click_ctrl_and_shift_select(cx: &mut TestAppContext) {
        let m = model();
        let (_host, cx) = open_fluent_test_window(cx, |_, _| ModelHost(m.clone()));
        let ids = |m: &Rc<RefCell<Model>>| -> Vec<String> {
            m.borrow().selection.iter().map(|s| s.to_string()).collect()
        };
        let none = gpui::Modifiers::none();
        let ctrl = gpui::Modifiers::control();
        let shift = gpui::Modifiers::shift();

        let p = row_point(cx, 0);
        cx.click_at(p, gpui::MouseButton::Left, none);
        assert_eq!(ids(&m), ["b"]);
        let p = row_point(cx, 2);
        cx.click_at(p, gpui::MouseButton::Left, ctrl);
        assert_eq!(ids(&m), ["b", "a"]);
        let p = row_point(cx, 0);
        cx.click_at(p, gpui::MouseButton::Left, ctrl);
        assert_eq!(ids(&m), ["a"]);
        let p = row_point(cx, 1);
        cx.click_at(p, gpui::MouseButton::Left, none);
        assert_eq!(ids(&m), ["c"]);
        let p = row_point(cx, 3);
        cx.click_at(p, gpui::MouseButton::Left, shift);
        assert_eq!(ids(&m), ["c", "a", "d"]);
    }

    #[gpui::test]
    fn selection_survives_refresh_by_row_key(cx: &mut TestAppContext) {
        let m = model();
        let (host, cx) = open_fluent_test_window(cx, |_, _| ModelHost(m.clone()));
        let p = row_point(cx, 2); // "a"
        cx.click_at(p, gpui::MouseButton::Left, gpui::Modifiers::none());
        assert_eq!(m.borrow().selection, vec![SharedString::from("a")]);
        // Refresh: reorder and replace the data, keeping row keys; "a" moves to the top.
        m.borrow_mut().rows = vec![("a", "101"), ("z", "1"), ("b", "21")];
        host.update(cx, |_, cx| cx.notify());
        cx.run_until_parked_with_frame();
        assert_eq!(m.borrow().selection, vec![SharedString::from("a")]);
        // Clicking the key's new position selects the same key.
        let p = row_point(cx, 0);
        cx.click_at(p, gpui::MouseButton::Left, gpui::Modifiers::none());
        assert_eq!(m.borrow().selection, vec![SharedString::from("a")]);
    }

    #[gpui::test]
    fn accessibility_snapshot_reports_grid_rows_and_cells(cx: &mut TestAppContext) {
        struct SnapHost;
        impl Render for SnapHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                DataTable::new()
                    .column(DataColumn::new("n", "Name"))
                    .column(DataColumn::new("s", "Size"))
                    .rows(
                        (0..2).map(|i| {
                            DataRow::new(format!("r{i}"), [format!("n{i}"), format!("{i}")])
                        }),
                    )
                    .selected("r1")
            }
        }
        let (_, vcx) = open_fluent_test_window(cx, |_, _| SnapHost);
        assert_eq!(
            vcx.accessibility_snapshot(),
            vec![
                "Window".to_string(),
                "Grid \"Data table\" [row_count=3, column_count=2]".to_string(),
                "Row \"Header\" [row_index=1]".to_string(),
                "ColumnHeader \"Name\" [column_index=1]".to_string(),
                "ColumnHeader \"Size\" [column_index=2]".to_string(),
                "Row \"n0, 0\" [selected=false, row_index=2]".to_string(),
                "Cell \"n0\" [column_index=1]".to_string(),
                "Cell \"0\" [column_index=2]".to_string(),
                "Row \"n1, 1\" [selected=true, row_index=3]".to_string(),
                "Cell \"n1\" [column_index=1]".to_string(),
                "Cell \"1\" [column_index=2]".to_string(),
            ]
        );
    }

    struct DensityHost;

    impl Render for DensityHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            DataTable::new()
                .column(DataColumn::new("n", "N"))
                .rows((0..2).map(|i| DataRow::new(format!("r{i}"), [format!("{i}")])))
        }
    }

    fn table_row_height(compact: bool, cx: &mut TestAppContext) -> f32 {
        let (host, cx) = open_fluent_test_window(cx, |_, _| DensityHost);
        if compact {
            cx.update(|_, app| {
                let theme = app.global_mut::<fluent_core::Theme>();
                theme.components = theme
                    .components
                    .with_row_density(fluent_core::RowDensity::Compact);
            });
            host.update(cx, |_, cx| cx.notify());
        }
        cx.run_until_parked_with_frame();
        let b = cx.selector_bounds("data-row-0").expect("row painted");
        f32::from(b.size.height)
    }

    #[gpui::test]
    fn table_rows_are_list_item_height_at_default_density(cx: &mut TestAppContext) {
        assert_eq!(table_row_height(false, cx), 32.0);
    }

    #[gpui::test]
    fn table_rows_follow_compact_density(cx: &mut TestAppContext) {
        assert_eq!(table_row_height(true, cx), 28.0);
    }

    struct EmptyMessageHost(Vec<DataRow>);

    impl Render for EmptyMessageHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            DataTable::new()
                .columns([DataColumn::new("n", "Name").width(160.0)])
                .rows(self.0.clone())
                .empty_message(if self.0.is_empty() {
                    "No torrents yet."
                } else {
                    "Empty"
                })
        }
    }

    /// `empty_message` used to force `DataTableState::Empty`, hiding rows that
    /// were also supplied.
    #[gpui::test]
    fn empty_message_does_not_hide_populated_rows(cx: &mut TestAppContext) {
        let rows = vec![DataRow::new("r0", ["Alpha"]), DataRow::new("r1", ["Beta"])];
        let (_, vcx) = open_fluent_test_window(cx, |_, _| EmptyMessageHost(rows));
        vcx.run_until_parked_with_frame();
        let snap = vcx.accessibility_snapshot();
        assert!(
            snap.iter().any(|l| l.contains("Cell \"Alpha\"")),
            "{snap:?}"
        );
        assert!(snap.iter().any(|l| l.contains("Cell \"Beta\"")), "{snap:?}");
        assert!(!snap.iter().any(|l| l.contains("Empty: Empty")), "{snap:?}");
    }

    #[gpui::test]
    fn empty_message_is_shown_for_a_ready_table_without_rows(cx: &mut TestAppContext) {
        let (_, vcx) = open_fluent_test_window(cx, |_, _| EmptyMessageHost(Vec::new()));
        vcx.run_until_parked_with_frame();
        let snap = vcx.accessibility_snapshot();
        assert!(
            snap.iter().any(|l| l.contains("Empty: No torrents yet.")),
            "{snap:?}"
        );
        assert!(!snap.iter().any(|l| l.contains("No rows")), "{snap:?}");
    }

    #[gpui::test]
    fn unbounded_table_renders_rows_in_fixed_and_auto_parents(cx: &mut TestAppContext) {
        struct UnboundedHost;
        impl Render for UnboundedHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div().w(px(340.0)).h(px(140.0)).child(
                            DataTable::new()
                                .id("fixed-parent-table")
                                .column(DataColumn::new("n", "Name").width(160.0))
                                .row(DataRow::new("r0", ["Alpha"]))
                                .row(DataRow::new("r1", ["Beta"])),
                        ),
                    )
                    .child(
                        DataTable::new()
                            .id("auto-parent-table")
                            .column(DataColumn::new("n", "Name").width(160.0))
                            .row(DataRow::new("s0", ["Gamma"]))
                            .row(DataRow::new("s1", ["Delta"]))
                            .row(DataRow::new("s2", ["Epsilon"])),
                    )
            }
        }
        let (_, vcx) = open_fluent_test_window(cx, |_, _| UnboundedHost);
        vcx.run_until_parked_with_frame();
        let fixed_bounds = vcx
            .selector_bounds("fixed-parent-table")
            .expect("fixed table painted");
        let auto_bounds = vcx
            .selector_bounds("auto-parent-table")
            .expect("auto table painted");
        // Header (32) + 2 rows (64) > 80px; header (32) + 3 rows (96) > 110px.
        assert!(
            f32::from(fixed_bounds.size.height) >= 80.0,
            "fixed-parent unbounded table collapsed: {fixed_bounds:?}"
        );
        assert!(
            f32::from(auto_bounds.size.height) >= 110.0,
            "auto-parent unbounded table collapsed: {auto_bounds:?}"
        );
        let snap = vcx.accessibility_snapshot();
        assert!(snap.iter().any(|l| l.contains("Cell \"Alpha\"")));
        assert!(snap.iter().any(|l| l.contains("Cell \"Epsilon\"")));
    }

    #[gpui::test]
    fn custom_cell_context_menu_and_column_resize_work(cx: &mut TestAppContext) {
        let right_clicked = Rc::new(RefCell::new(Vec::<String>::new()));
        let resized = Rc::new(RefCell::new(Vec::<(String, f32)>::new()));

        struct RichHost {
            right_clicked: Rc<RefCell<Vec<String>>>,
            resized: Rc<RefCell<Vec<(String, f32)>>>,
        }
        impl Render for RichHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let rc = self.right_clicked.clone();
                let rz = self.resized.clone();
                DataTable::new()
                    .id("rich-table")
                    .column(DataColumn::new("name", "Name").width(160.0))
                    .column(DataColumn::new("progress", "Progress").width(120.0))
                    .row(DataRow::new(
                        "row-1",
                        [
                            DataCell::new("Ubuntu ISO"),
                            DataCell::new("50%").element(|_, _| {
                                div()
                                    .debug_selector(|| "custom-progress-cell".to_string())
                                    .child("50% bar")
                                    .into_any_element()
                            }),
                        ],
                    ))
                    .on_row_context_menu(move |id, _, _, _| {
                        rc.borrow_mut().push(id.to_string());
                    })
                    .on_column_resize(move |col, width, _, _| {
                        rz.borrow_mut().push((col.to_string(), width));
                    })
            }
        }

        let (_, vcx) = open_fluent_test_window(cx, {
            let right_clicked = right_clicked.clone();
            let resized = resized.clone();
            move |_, _| RichHost {
                right_clicked,
                resized,
            }
        });
        vcx.run_until_parked_with_frame();
        assert!(
            vcx.selector_bounds("custom-progress-cell").is_some(),
            "custom cell element should paint"
        );
        let row_bounds = vcx.selector_bounds("data-row-0").expect("row painted");
        let mid = gpui::point(
            row_bounds.origin.x + px(40.0),
            row_bounds.origin.y + row_bounds.size.height * 0.5,
        );
        vcx.click_at(mid, MouseButton::Right, gpui::Modifiers::none());
        assert_eq!(*right_clicked.borrow(), vec!["row-1".to_string()]);

        // Clicking the resize handle invokes on_column_resize (+8px) without sorting.
        vcx.click_selector("data-column-resize-1");
        assert_eq!(*resized.borrow(), vec![("progress".to_string(), 128.0)]);
    }

    #[gpui::test]
    fn unbounded_table_clamps_to_constrained_parent_and_reveals_last_row(cx: &mut TestAppContext) {
        struct OverflowTableHost {
            selected: Option<String>,
        }
        impl Render for OverflowTableHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut table = DataTable::new()
                    .id("overflow-table")
                    .column(DataColumn::new("n", "Name").width(160.0).fill(true))
                    .rows((0..25).map(|i| DataRow::new(format!("r{i}"), [format!("Row {i}")])));
                if let Some(sel) = &self.selected {
                    table = table.selected(sel.clone());
                }
                div().w(px(340.0)).h(px(140.0)).child(table)
            }
        }
        let (host, vcx) = open_fluent_test_window(cx, |_, _| OverflowTableHost { selected: None });
        vcx.run_until_parked_with_frame();
        let bounds = vcx
            .selector_bounds("overflow-table")
            .expect("overflow table painted");
        assert!(
            f32::from(bounds.size.height) <= 140.5 && f32::from(bounds.size.height) >= 100.0,
            "expected clamped height in 140px box, got {bounds:?}"
        );
        host.update(vcx, |h, cx| {
            h.selected = Some("r24".to_string());
            cx.notify();
        });
        vcx.run_until_parked_with_frame();
        let snap = vcx.accessibility_snapshot();
        assert!(
            snap.iter().any(|l| l.contains("Cell \"Row 24\"")),
            "expected reveal to scroll Row 24 into view: {snap:?}"
        );
    }

    #[gpui::test]
    fn fill_height_table_fills_definite_parent_even_when_short(cx: &mut TestAppContext) {
        struct FillHost;
        impl Render for FillHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().w(px(340.0)).h(px(260.0)).child(
                    DataTable::new()
                        .id("fill-table")
                        .fill_height(true)
                        .column(DataColumn::new("n", "Name").width(160.0))
                        .row(DataRow::new("r0", ["Only one"])),
                )
            }
        }
        let (_, vcx) = open_fluent_test_window(cx, |_, _| FillHost);
        vcx.run_until_parked_with_frame();
        let bounds = vcx
            .selector_bounds("fill-table")
            .expect("fill table painted");
        assert!(
            f32::from(bounds.size.height) >= 258.0,
            "expected fill_height table to fill 260px parent, got {bounds:?}"
        );
    }

    /// A `fill(true)` column must have the same width in the header and in
    /// every body row, so the following columns line up (rtbit-fluent
    /// screenshots: body rows shrank to the columns' `min_w`).
    #[gpui::test]
    fn fill_column_has_same_width_in_header_and_body(cx: &mut TestAppContext) {
        struct WideHost;
        impl Render for WideHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().w(px(800.0)).h(px(300.0)).child(
                    DataTable::new()
                        .id("wide-table")
                        .column(DataColumn::new("n", "Name").width(120.0).fill(true))
                        .column(DataColumn::new("s", "Size").width(100.0))
                        .row(DataRow::new("r0", ["Alpha", "1"]))
                        .row(DataRow::new("r1", ["Beta", "2"])),
                )
            }
        }
        let (_, vcx) = open_fluent_test_window(cx, |_, _| WideHost);
        vcx.run_until_parked_with_frame();
        let head0 = vcx.selector_bounds("data-header-0").expect("header 0");
        let head1 = vcx.selector_bounds("data-header-1").expect("header 1");
        let body0 = vcx.selector_bounds("data-cell-0-0").expect("body 0,0");
        let body1 = vcx.selector_bounds("data-cell-0-1").expect("body 0,1");
        let row0 = vcx.selector_bounds("data-row-0").expect("row 0");
        let header_row_w = f32::from(head0.size.width) + f32::from(head1.size.width);
        assert!(
            f32::from(head0.size.width) > 650.0,
            "fill column should stretch in the header: {head0:?}"
        );
        assert!(
            (f32::from(head0.size.width) - f32::from(body0.size.width)).abs() < 0.5,
            "fill column width differs: header {head0:?} body {body0:?}"
        );
        assert!(
            (f32::from(head1.origin.x) - f32::from(body1.origin.x)).abs() < 0.5,
            "second column misaligned: header {head1:?} body {body1:?}"
        );
        assert!(
            (f32::from(row0.size.width) - header_row_w).abs() < 0.5,
            "body row should span the table width: row {row0:?} header {header_row_w}"
        );
    }

    struct GridHost {
        borderless: bool,
        compact: bool,
        striped: bool,
        header_clicks: Rc<RefCell<Vec<gpui::Point<gpui::Pixels>>>>,
    }

    impl Render for GridHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.header_clicks.clone();
            DataTable::new()
                .id("grid-table")
                .column(DataColumn::new("n", "N").width(100.0))
                .rows((0..5).map(|i| DataRow::new(format!("r{i}"), [format!("{i}")])))
                .selected("r1")
                .selected_ids(["r1", "r3"])
                .borderless(self.borderless)
                .compact(self.compact)
                .striped(self.striped)
                .on_header_context_menu(move |pos, _, _| log.borrow_mut().push(pos))
        }
    }

    fn open_grid(
        cx: &mut TestAppContext,
        borderless: bool,
        compact: bool,
    ) -> (
        &mut gpui::VisualTestContext,
        Rc<RefCell<Vec<gpui::Point<gpui::Pixels>>>>,
    ) {
        let clicks = Rc::new(RefCell::new(Vec::new()));
        let log = clicks.clone();
        let (_, vcx) = open_fluent_test_window(cx, move |_, _| GridHost {
            borderless,
            compact,
            striped: true,
            header_clicks: log,
        });
        vcx.run_until_parked_with_frame();
        (vcx, clicks)
    }

    #[gpui::test]
    fn borderless_rows_sit_flush_with_the_table_edge(cx: &mut TestAppContext) {
        let (vcx, _) = open_grid(cx, true, false);
        let table = vcx.selector_bounds("grid-table").expect("table");
        let row = vcx.selector_bounds("data-row-0").expect("row");
        assert_eq!(row.origin.x, table.origin.x);
        assert_eq!(row.size.width, table.size.width);
    }

    #[gpui::test]
    fn bordered_table_insets_rows_by_its_border(cx: &mut TestAppContext) {
        let (vcx, _) = open_grid(cx, false, false);
        let table = vcx.selector_bounds("grid-table").expect("table");
        let row = vcx.selector_bounds("data-row-0").expect("row");
        assert_eq!(f32::from(row.origin.x - table.origin.x), 1.0);
    }

    #[gpui::test]
    fn selected_ids_highlight_every_matching_row(cx: &mut TestAppContext) {
        let (vcx, _) = open_grid(cx, false, false);
        for (selector, expected) in [
            ("data-row-indicator-0", false),
            ("data-row-indicator-1", true),
            ("data-row-indicator-2", false),
            ("data-row-indicator-3", true),
            ("data-row-indicator-4", false),
        ] {
            assert_eq!(
                vcx.selector_bounds(selector).is_some(),
                expected,
                "{selector}"
            );
        }
        let bar = vcx.selector_bounds("data-row-indicator-3").expect("bar");
        assert_eq!(f32::from(bar.size.width), SELECTION_BAR_WIDTH);
        let snapshot = vcx.accessibility_snapshot();
        assert!(
            snapshot.iter().filter(|n| n.contains("selected")).count() >= 2,
            "{snapshot:?}"
        );
    }

    #[gpui::test]
    fn compact_rows_are_26px(cx: &mut TestAppContext) {
        let (vcx, _) = open_grid(cx, false, true);
        let row = vcx.selector_bounds("data-row-0").expect("row");
        assert_eq!(f32::from(row.size.height), COMPACT_ROW_HEIGHT);
    }

    #[test]
    fn row_background_stripes_and_selection_wash() {
        let colors = fluent_core::Theme::dark().colors;
        let plain = row_background(&colors, false, true, false);
        let stripe = row_background(&colors, false, true, true);
        let sel = row_background(&colors, true, true, true);
        let sel_blur = row_background(&colors, true, false, false);
        assert_eq!(plain, colors.surface);
        assert_ne!(stripe, plain);
        assert_ne!(sel, stripe);
        assert_ne!(sel, sel_blur);
        assert_eq!(sel.a, 1.0);
        assert_ne!(
            selection_bar_color(&colors, true),
            selection_bar_color(&colors, false)
        );
    }

    #[gpui::test]
    fn header_right_click_reports_position(cx: &mut TestAppContext) {
        let (vcx, clicks) = open_grid(cx, false, false);
        let head = vcx.selector_bounds("data-header-0").expect("header");
        let at = head.center();
        vcx.click_at(at, MouseButton::Right, gpui::Modifiers::none());
        assert_eq!(*clicks.borrow(), vec![at]);
    }

    #[gpui::test]
    fn grid_and_rows_expose_accessible_names(cx: &mut TestAppContext) {
        struct TableHost;
        impl Render for TableHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                DataTable::new()
                    .aria_label("Transfers")
                    .column(DataColumn::new("name", "Name").width(150.0))
                    .column(DataColumn::new("status", "Status").width(100.0))
                    .row(DataRow::new("r1", ["Ubuntu ISO", "Downloading"]))
                    .row(DataRow::new("r2", ["Fedora ISO", "Seeding"]).aria_label("Custom row"))
            }
        }
        let (_view, vcx) = open_fluent_test_window(cx, |_, _| TableHost);
        let snapshot = vcx.accessibility_snapshot().join("\n");
        assert!(snapshot.contains("Grid \"Transfers\""), "{snapshot}");
        assert!(snapshot.contains("Row \"Header\""), "{snapshot}");
        assert!(
            snapshot.contains("Row \"Ubuntu ISO, Downloading\""),
            "{snapshot}"
        );
        assert!(snapshot.contains("Row \"Custom row\""), "{snapshot}");
    }
}
