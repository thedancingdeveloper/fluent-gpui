//! Gallery routes organised by Fluent 2 component family.
//!
//! The sidebar lists the families; the content pane shows the active family's
//! page. Every page is a regression matrix: state variants side by side. The
//! theme row on top switches light, dark, high contrast and RTL so each
//! family can be checked in every variant without leaving the page.

use crate::pages::{InputsPage, LayoutPage, StatusPage};
use crate::pages_more::{DataDisplayPage, MenusPage, OverlaysPage};
use fluent_core::gpui::SharedString;
use fluent_core::gpui::{
    div, prelude::*, px, AnyElement, AnyView, App, Context, Entity, FocusHandle, IntoElement,
    Render, ScrollHandle, Window,
};
use fluent_core::{LayoutDirection, Theme, ThemeProvider as _};
use fluent_layout::{
    drag_source, drop_target, DragOperation, DropPolicy, GroupedVirtualList, SettingsNav,
    SettingsNavItem, SettingsNavSection, VirtualList, VirtualListGroup,
};
use fluent_primitives::{
    Button, ButtonAppearance, ButtonIconPosition, ButtonShape, ButtonSize, Checkbox, CheckboxState,
    Chip, Divider, Expander, InputCapture, Label, LabelSize, Link, LinkAppearance, RadioGroup,
    Scrollbar, Switch, TerminalCell, TerminalGrid, TerminalView, ToggleButton, VideoSurface,
};

pub struct GroupedListPage;

impl Render for GroupedListPage {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let groups = vec![
            VirtualListGroup::new("inbox", "Inbox", 8),
            VirtualListGroup::new("archive", "Archive", 6).expanded(false),
            VirtualListGroup::new("large", "Large collection", 1000),
        ];
        GroupedVirtualList::new("gallery-grouped-list", groups, |group, row, _, _| {
            Label::new(format!("Group {group} · item {row}")).into_any_element()
        })
        .row_height(32.0)
        .into_any_element()
    }
}

/// Scrollbar demos: a virtual list, a two-axis scroller and an always-visible bar.
pub struct ScrollbarPage {
    both: ScrollHandle,
    always: ScrollHandle,
}

impl ScrollbarPage {
    pub fn new() -> Self {
        Self {
            both: ScrollHandle::new(),
            always: ScrollHandle::new(),
        }
    }
}

impl Render for ScrollbarPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors.clone();
        let frame = move || {
            div()
                .relative()
                .w(px(260.0))
                .h(px(260.0))
                .overflow_hidden()
                .border_1()
                .border_color(colors.stroke_neutral)
        };
        let rows = |n: usize| {
            div().flex().flex_col().children((0..n).map(|i| {
                div()
                    .h(px(32.0))
                    .px_3()
                    .child(Label::new(format!("Row {i}")))
            }))
        };
        div()
            .flex()
            .gap_3()
            .child(
                frame().child(
                    VirtualList::new("gallery-scrollbar-list", 1000, |i, _, _| {
                        Label::new(format!("Virtual row {i}")).into_any_element()
                    })
                    .row_height(32.0)
                    .scrollbar(true),
                ),
            )
            .child(
                frame()
                    .child(
                        div()
                            .id("gallery-scrollbar-both")
                            .size_full()
                            .overflow_scroll()
                            .track_scroll(&self.both)
                            .child(div().w(px(600.0)).child(rows(40))),
                    )
                    .child(Scrollbar::new(
                        "gallery-scrollbar-both-v",
                        self.both.clone(),
                    ))
                    .child(
                        Scrollbar::new("gallery-scrollbar-both-h", self.both.clone()).horizontal(),
                    ),
            )
            .child(
                frame()
                    .child(
                        div()
                            .id("gallery-scrollbar-always")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.always)
                            .child(rows(40)),
                    )
                    .child(
                        Scrollbar::new("gallery-scrollbar-always-v", self.always.clone())
                            .always_visible(),
                    ),
            )
    }
}

pub struct VideoPage {
    pub surface: Entity<VideoSurface>,
}
impl Render for VideoPage {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .child(Label::new("VideoSurface — synthetic gradient"))
            .child(self.surface.clone())
    }
}
pub struct TerminalPage {
    pub terminal: Entity<TerminalView>,
}
impl Render for TerminalPage {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .child(Label::new("TerminalView — scripted terminal text"))
            .child(self.terminal.clone())
    }
}
#[derive(Default)]
pub struct EventLog;
impl Render for EventLog {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p_2().child(
            "Click or press a key to exercise InputCapture (events are synthetic in this page).",
        )
    }
}
pub struct InputPage {
    pub capture: Entity<InputCapture>,
}
impl Render for InputPage {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(Label::new("InputCapture — live key and pointer event log"))
            .child(self.capture.clone())
    }
}
pub struct ExpanderPage;
impl Render for ExpanderPage {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(Label::new(
                "Expander — collapsed, expanded, and disabled states",
            ))
            .child(
                Expander::new("collapsed", "Collapsed")
                    .content(Label::new("Hidden until expanded").into_any_element()),
            )
            .child(
                Expander::new("expanded", "Expanded")
                    .expanded(true)
                    .content(Label::new("Visible content").into_any_element()),
            )
            .child(
                Expander::new("disabled", "Disabled")
                    .disabled(true)
                    .content(Label::new("Unavailable content").into_any_element()),
            )
    }
}

/// Small contract demo: the source and target are intentionally generic so
/// this page exercises the same API an application uses for pane actions.
pub struct DragDropPage {
    focus_handle: FocusHandle,
}

impl DragDropPage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }
}

struct DragGhost;

impl Render for DragGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Label::new("Dragging item").into_any_element()
    }
}

impl Render for DragDropPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let source = drag_source(
            div().p_3().bg(cx.theme().colors.surface_dim),
            "gallery-drag-source",
            1_u32,
            |_value, _offset, _window, cx| cx.new(|_| DragGhost),
        );
        let target = drop_target(
            div()
                .p_3()
                .border_1()
                .border_color(cx.theme().colors.stroke_neutral_subtle),
            "gallery-drop-target",
            self.focus_handle.clone(),
            cx.theme().colors.focus_ring,
            DropPolicy::new(|value: &u32| *value == 1),
            |_value, operation: DragOperation, _window, _cx| {
                let _ = operation;
                true
            },
            Some(1_u32),
        );
        div()
            .flex()
            .gap_3()
            .child(source.child(Label::new("Drag this item")))
            .child(target.child(Label::new("Drop here (Enter/Space)")))
    }
}

/// A Fluent 2 component family, one gallery route each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    ButtonsAndLinks,
    Selection,
    Text,
    StatusAndFeedback,
    DataAndLists,
    DataDisplay,
    DateAndInput,
    Layout,
    Overlays,
    Menus,
    Media,
    ThemeAndDirection,
}

impl Family {
    pub const ALL: [Family; 12] = [
        Family::ButtonsAndLinks,
        Family::Selection,
        Family::Text,
        Family::StatusAndFeedback,
        Family::DataAndLists,
        Family::DataDisplay,
        Family::DateAndInput,
        Family::Layout,
        Family::Overlays,
        Family::Menus,
        Family::Media,
        Family::ThemeAndDirection,
    ];

    /// The navigation id of this family: its variant name.
    pub fn id(self) -> String {
        format!("{self:?}")
    }

    /// The family whose navigation id is `id`.
    pub fn from_id(id: &str) -> Option<Family> {
        Family::ALL.into_iter().find(|f| f.id() == id)
    }

    /// Where this family's item sits in the sidebar: (section index, item index).
    #[cfg(test)]
    pub fn nav_position(self) -> (usize, usize) {
        let mut sections: Vec<(&'static str, usize)> = Vec::new();
        let mut position = (0, 0);
        for family in Family::ALL {
            let si = match sections.iter().position(|(t, _)| *t == family.section()) {
                Some(si) => si,
                None => {
                    sections.push((family.section(), 0));
                    sections.len() - 1
                }
            };
            if family == self {
                position = (si, sections[si].1);
            }
            sections[si].1 += 1;
        }
        position
    }

    /// The sidebar section this family sits in.
    pub fn section(self) -> &'static str {
        match self {
            Family::ButtonsAndLinks
            | Family::Selection
            | Family::Text
            | Family::DateAndInput
            | Family::StatusAndFeedback => "Primitives",
            Family::Layout | Family::DataAndLists | Family::DataDisplay => "Layout and data",
            Family::Overlays | Family::Menus => "Overlays and menus",
            Family::Media | Family::ThemeAndDirection => "Other",
        }
    }

    /// The `scripts/screenshots.sh` component names that capture this family.
    ///
    /// The shell chrome (title bar, tab strip, ribbon) is live around every
    /// page, and the sidebar is the settings nav, so those are listed under
    /// Layout. A test keeps these in step with the screenshot script and the
    /// screenshots binary.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn screenshots(self) -> &'static [&'static str] {
        match self {
            Family::ButtonsAndLinks => &["button", "icon-button", "toggle-button"],
            Family::Selection => &["checkbox", "switch", "radio-group", "chip"],
            Family::Text => &["label", "badge", "divider", "card", "section-header"],
            Family::StatusAndFeedback => &[
                "progress-bar",
                "spinner",
                "skeleton",
                "connection-badge",
                "message-bar",
                "states",
            ],
            Family::DataAndLists => &[],
            Family::DataDisplay => &["data-table", "selectable-list", "document-viewer"],
            Family::DateAndInput => &[
                "text-input",
                "textarea",
                "searchbox",
                "dropdown",
                "combobox",
                "field",
                "token-input",
                "date-time-picker",
            ],
            Family::Layout => &[
                "toolbar",
                "tree",
                "tab-strip",
                "title-bar",
                "ribbon",
                "settings-nav",
            ],
            Family::Overlays => &[
                "toast",
                "dialog",
                "flyout",
                "popover",
                "tooltip",
                "suggestion-popover",
            ],
            Family::Menus => &[
                "context-menu",
                "command-palette",
                "menu-bar-open",
                "submenu-open",
            ],
            Family::Media => &["avatar", "app-dot"],
            Family::ThemeAndDirection => &[],
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Family::ButtonsAndLinks => "Buttons and links",
            Family::Selection => "Selection controls",
            Family::Text => "Text and labels",
            Family::StatusAndFeedback => "Status and feedback",
            Family::DataAndLists => "Data and lists",
            Family::DataDisplay => "Data display",
            Family::DateAndInput => "Inputs",
            Family::Layout => "Layout components",
            Family::Overlays => "Overlays",
            Family::Menus => "Menus and commands",
            Family::Media => "Terminal and video",
            Family::ThemeAndDirection => "Theme and direction",
        }
    }
}

/// Pre-built views for the pages that wrap existing demos.
pub struct DemoViews {
    pub status: Vec<AnyView>,
    pub data: Vec<AnyView>,
    pub date_input: Vec<AnyView>,
    pub layout: Vec<AnyView>,
    pub data_display: Vec<AnyView>,
    pub overlays: Vec<AnyView>,
    pub menus: Vec<AnyView>,
    pub media: Vec<AnyView>,
    pub theme: Vec<AnyView>,
}

impl DemoViews {
    /// Builds every demo page the gallery shows.
    pub fn build(cx: &mut App) -> Self {
        let video = cx.new(VideoSurface::new);
        video.update(cx, |surface, cx| {
            let mut pixels = Vec::with_capacity(160 * 90 * 4);
            for y in 0..90u32 {
                for x in 0..160u32 {
                    pixels.extend([((x * 255) / 159) as u8, ((y * 255) / 89) as u8, 180, 255]);
                }
            }
            let _ = surface.submit_frame(160, 90, pixels, cx);
        });
        let video_page = cx.new(|_| VideoPage { surface: video });

        let grid = cx.new(|_| TerminalGrid::new(64, 12));
        grid.update(cx, |grid, _| {
            for (row, line) in [
                "Fluent terminal demo",
                "$ cargo run --example gallery",
                "[  OK  ] compositor connected",
                "[  OK  ] synthetic output ready",
                "Type, scroll, and select this terminal surface.",
            ]
            .iter()
            .enumerate()
            {
                grid.write_str(row, 0, line, TerminalCell::new(' '));
            }
        });
        let terminal = cx.new(|cx| TerminalView::new(grid, cx).label("Scripted terminal"));
        let terminal_page = cx.new(|_| TerminalPage { terminal });

        let capture_log = cx.new(|_| EventLog);
        let capture = cx.new(|cx| InputCapture::new(cx).content(capture_log.clone().into()));
        let input_page = cx.new(|_| InputPage { capture });

        let expander_page = cx.new(|_| ExpanderPage);
        let drag_drop_page = cx.new(DragDropPage::new);
        let grouped_list_page = cx.new(|_| GroupedListPage);
        let scrollbar_page = cx.new(|_| ScrollbarPage::new());
        let inputs_page = cx.new(InputsPage::new);
        let status_page = cx.new(|_| StatusPage);
        let layout_page = cx.new(|_| LayoutPage);
        let data_display_page = cx.new(DataDisplayPage::new);
        let overlays_page = cx.new(OverlaysPage::new);
        let menus_page = cx.new(MenusPage::new);
        Self {
            status: vec![status_page.into()],
            data: vec![
                drag_drop_page.into(),
                grouped_list_page.into(),
                scrollbar_page.into(),
            ],
            date_input: vec![inputs_page.into()],
            layout: vec![layout_page.into()],
            data_display: vec![data_display_page.into()],
            overlays: vec![overlays_page.into()],
            menus: vec![menus_page.into()],
            media: vec![video_page.into(), terminal_page.into()],
            theme: vec![input_page.into(), expander_page.into()],
        }
    }
}

pub struct FamilyHost {
    active: Family,
    demos: DemoViews,
}

impl FamilyHost {
    /// Shows a family page, as the sidebar does.
    pub fn set_active(&mut self, family: Family, cx: &mut Context<Self>) {
        self.active = family;
        cx.notify();
    }

    /// The first page view of `family`, for tests that drive a page directly.
    #[cfg(test)]
    pub fn page_view(&self, family: Family) -> Option<AnyView> {
        let views = match family {
            Family::Overlays => &self.demos.overlays,
            Family::Menus => &self.demos.menus,
            _ => return None,
        };
        views.first().cloned()
    }

    /// The family page being shown.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn active(&self) -> Family {
        self.active
    }

    pub fn new(demos: DemoViews) -> Self {
        Self {
            active: Family::ButtonsAndLinks,
            demos,
        }
    }

    fn section(title: &'static str, items: Vec<AnyElement>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(Label::new(title).size(LabelSize::Subtitle))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .children(items),
            )
            .child(Divider::horizontal())
    }

    /// Pages that size to their content instead of a fixed-height frame.
    fn pages(views: &[AnyView]) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(views.iter().cloned())
    }

    fn views(views: &[AnyView]) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(views.iter().map(|v| {
                div()
                    .h(fluent_core::gpui::px(300.0))
                    .relative()
                    .overflow_hidden()
                    .child(v.clone())
            }))
    }

    fn buttons() -> impl IntoElement {
        let appearances = [
            ("Secondary", ButtonAppearance::Secondary),
            ("Primary", ButtonAppearance::Primary),
            ("Outline", ButtonAppearance::Outline),
            ("Subtle", ButtonAppearance::Subtle),
            ("Transparent", ButtonAppearance::Transparent),
        ];
        let enabled = appearances
            .iter()
            .map(|(n, a)| {
                Button::new(format!("b-{n}"))
                    .label(*n)
                    .appearance(*a)
                    .into_any_element()
            })
            .collect();
        let disabled = appearances
            .iter()
            .map(|(n, a)| {
                Button::new(format!("bd-{n}"))
                    .label(*n)
                    .appearance(*a)
                    .disabled(true)
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(Self::section("Button appearances", enabled))
            .child(Self::section("Button appearances, disabled", disabled))
            .child(Self::section(
                "Button shapes and sizes",
                vec![
                    Button::new("shape-r").label("Rounded").into_any_element(),
                    Button::new("shape-s")
                        .label("Square")
                        .shape(ButtonShape::Square)
                        .into_any_element(),
                    Button::new("shape-c")
                        .label("Circular")
                        .shape(ButtonShape::Circular)
                        .into_any_element(),
                    Button::new("size-c")
                        .label("Small")
                        .size(ButtonSize::Small)
                        .into_any_element(),
                    Button::new("size-m")
                        .label("Medium")
                        .size(ButtonSize::Medium)
                        .into_any_element(),
                    Button::new("size-l")
                        .label("Large")
                        .size(ButtonSize::Large)
                        .into_any_element(),
                    Button::new("icon-after")
                        .label("Icon after")
                        .icon("icons/add.svg")
                        .icon_position(ButtonIconPosition::After)
                        .into_any_element(),
                ],
            ))
            .child(Self::section(
                "Toggle button",
                vec![
                    ToggleButton::new("t-off").label("Off").into_any_element(),
                    ToggleButton::new("t-on")
                        .label("On")
                        .selected(true)
                        .into_any_element(),
                    ToggleButton::new("t-dis")
                        .label("Disabled")
                        .disabled(true)
                        .into_any_element(),
                ],
            ))
            .child(Self::section(
                "Link",
                vec![
                    Link::new("l-def", "Default").into_any_element(),
                    Link::new("l-sub", "Subtle")
                        .appearance(LinkAppearance::Subtle)
                        .into_any_element(),
                    Link::new("l-dis", "Disabled")
                        .disabled(true)
                        .into_any_element(),
                ],
            ))
    }

    fn selection() -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(Self::section(
                "Checkbox: unchecked, checked, indeterminate, disabled",
                vec![
                    Checkbox::new("c-un").label("Unchecked").into_any_element(),
                    Checkbox::new("c-ch")
                        .label("Checked")
                        .checked(true)
                        .into_any_element(),
                    Checkbox::new("c-in")
                        .label("Mixed")
                        .state(CheckboxState::Indeterminate)
                        .into_any_element(),
                    Checkbox::new("c-dis")
                        .label("Disabled")
                        .disabled(true)
                        .into_any_element(),
                    Checkbox::new("c-dis-on")
                        .label("Disabled, checked")
                        .checked(true)
                        .disabled(true)
                        .into_any_element(),
                ],
            ))
            .child(Self::section(
                "Switch: off, on, disabled",
                vec![
                    Switch::new("s-off").label("Off").into_any_element(),
                    Switch::new("s-on").label("On").on(true).into_any_element(),
                    Switch::new("s-dis")
                        .label("Disabled")
                        .disabled(true)
                        .into_any_element(),
                ],
            ))
            .child(Self::section(
                "Radio group: enabled and disabled",
                vec![
                    RadioGroup::new("r-en")
                        .label("Enabled")
                        .option("a", "Alpha")
                        .option("b", "Beta")
                        .selected("a")
                        .into_any_element(),
                    RadioGroup::new("r-dis")
                        .label("Disabled")
                        .option("a", "Alpha")
                        .option("b", "Beta")
                        .selected("b")
                        .disabled(true)
                        .into_any_element(),
                ],
            ))
            .child(Self::section(
                "Chip",
                vec![Chip::new("chip", "Filter: open").into_any_element()],
            ))
    }

    fn text() -> impl IntoElement {
        let sizes = [
            ("Caption", LabelSize::Caption),
            ("Body", LabelSize::Body),
            ("Subtitle", LabelSize::Subtitle),
            ("Title", LabelSize::Title),
            ("Display", LabelSize::Display),
        ];
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(Self::section(
                "Label sizes",
                sizes
                    .iter()
                    .map(|(n, s)| Label::new(*n).size(*s).into_any_element())
                    .collect(),
            ))
            .child(Self::section(
                "Label variants",
                vec![
                    Label::eyebrow("Eyebrow").into_any_element(),
                    Label::new("A long label that is truncated to its container")
                        .truncate()
                        .into_any_element(),
                ],
            ))
    }
}

impl Render for FamilyHost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors.clone();
        let rtl = LayoutDirection::current(cx).is_rtl();
        let page: AnyElement = match self.active {
            Family::ButtonsAndLinks => Self::buttons().into_any_element(),
            Family::Selection => Self::selection().into_any_element(),
            Family::Text => Self::text().into_any_element(),
            Family::StatusAndFeedback => Self::pages(&self.demos.status).into_any_element(),
            Family::DataAndLists => Self::views(&self.demos.data).into_any_element(),
            Family::DateAndInput => Self::pages(&self.demos.date_input).into_any_element(),
            Family::Layout => Self::pages(&self.demos.layout).into_any_element(),
            Family::DataDisplay => Self::pages(&self.demos.data_display).into_any_element(),
            Family::Overlays => Self::pages(&self.demos.overlays).into_any_element(),
            Family::Menus => Self::pages(&self.demos.menus).into_any_element(),
            Family::Media => Self::views(&self.demos.media).into_any_element(),
            Family::ThemeAndDirection => Self::views(&self.demos.theme).into_any_element(),
        };
        let variants = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(Label::new("Variant:"))
            .child(
                Button::new("v-light")
                    .label("Light")
                    .on_click(|_, _, cx| Theme::apply_light(cx)),
            )
            .child(
                Button::new("v-dark")
                    .label("Dark")
                    .on_click(|_, _, cx| Theme::apply_dark(cx)),
            )
            .child(
                Button::new("v-hc")
                    .label("High contrast")
                    .on_click(|_, _, cx| Theme::apply_high_contrast(cx)),
            )
            .child(
                ToggleButton::new("v-rtl")
                    .label("RTL")
                    .selected(rtl)
                    .on_click(|_, _, _, cx| LayoutDirection::toggle(cx)),
            );
        div()
            .id("family-page")
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .bg(colors.surface)
            .text_color(colors.on_neutral)
            .child(Label::new(self.active.title()).size(LabelSize::Title))
            .child(variants)
            .child(Divider::horizontal())
            .child(page)
    }
}

/// Sidebar navigation: a settings nav with one item per family, grouped in
/// sections. Selecting an item shows that family's page.
pub fn gallery_nav(host: Entity<FamilyHost>, cx: &mut Context<SettingsNav>) -> SettingsNav {
    let mut sections: Vec<SettingsNavSection> = Vec::new();
    for family in Family::ALL {
        let item = SettingsNavItem::new(family.id(), family.title());
        match sections
            .iter_mut()
            .find(|s| s.title.as_ref() == family.section())
        {
            Some(section) => section.items.push(item),
            None => sections.push(SettingsNavSection::new(family.section()).item(item)),
        }
    }
    let nav = sections
        .into_iter()
        .fold(SettingsNav::new(cx), |nav, section| nav.section(section));
    nav.on_select(move |id: SharedString, cx| {
        if let Some(family) = Family::from_id(&id) {
            host.update(cx, |h, cx| h.set_active(family, cx));
        }
    })
}

#[test]
fn media_page_paints_video_and_terminal_content() {
    use fluent_core::gpui::TestAppContext;
    let mut app = TestAppContext::single();
    let (host, cx) = fluent_test_utils::open_fluent_test_window(&mut app, |_, cx| {
        FamilyHost::new(DemoViews::build(cx))
    });
    host.update(cx, |host, cx| host.set_active(Family::Media, cx));
    cx.run_until_parked_with_frame();
    host.read_with(cx, |host, app| {
        let media = &host.demos.media;
        let video = media[0].clone().downcast::<VideoPage>().ok().unwrap();
        let layout = video.read(app).surface.read(app).layout().unwrap();
        assert!(layout.content.size.width > px(0.) && layout.content.size.height > px(0.));
        let page = media[1].clone().downcast::<TerminalPage>().ok().unwrap();
        let terminal = page.read(app).terminal.read(app);
        assert!(terminal
            .accessible_text(app)
            .contains("Fluent terminal demo"));
    });
}
