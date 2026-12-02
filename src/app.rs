use crate::search::Searcher;
use crate::theme::{Icon, IconDirs, IconKind, current_theme, load_index};
// The actions! macro expands to paths rooted at `gpui`.
use gpui_linux_look_and_feel::gpui;
use gpui_linux_look_and_feel::{
    EmptyState, Toast,
    gpui::{
        AnyElement, App, AppContext as _, ClipboardItem, Context, Div, Entity, Focusable as _,
        Image, ImageFormat, InteractiveElement as _, IntoElement, KeyBinding, ObjectFit,
        ParentElement as _, Render, ScrollStrategy, SharedString, StatefulInteractiveElement as _,
        Styled as _, StyledImage as _, UniformListScrollHandle, Window, actions, div, img, px, svg,
        uniform_list,
    },
    gpui_component::{
        ActiveTheme as _, h_flex,
        input::{InputEvent, InputState},
        tooltip::Tooltip,
        v_flex,
    },
    toast,
};
use std::{ops::Range, sync::Arc};

const CELL: f32 = 80.;
const ICON: f32 = 32.;
// Horizontal padding around the grid (2 x 12).
const GRID_CHROME: f32 = 24.;
const LOGO: &[u8] = include_bytes!("../assets/whisker.svg");

actions!(whisker, [FocusSearch]);

pub fn bind_search_shortcut(search: Entity<InputState>, cx: &mut App) {
    cx.bind_keys([KeyBinding::new("ctrl-f", FocusSearch, None)]);
    cx.on_action(move |_: &FocusSearch, cx| {
        if let Some(window) = cx.active_window() {
            window
                .update(cx, |_, window, cx| {
                    search.read(cx).focus_handle(cx).focus(window, cx)
                })
                .ok();
        }
    });
}

pub struct Whisker {
    pub search: Entity<InputState>,
    icons: Option<Vec<Icon>>,
    visible: Vec<usize>,
    symbolic_only: bool,
    searcher: Searcher,
    logo: Arc<Image>,
    scroll: UniformListScrollHandle,
}

fn columns(width: f32, cell: f32) -> usize {
    ((width / cell).floor() as usize).max(1)
}

impl Whisker {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search icons…"));
        cx.subscribe(&search, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.refilter(cx);
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let icons = cx
                .background_spawn(async {
                    load_index(&current_theme(), &IconDirs::from_env(), ICON as u32)
                })
                .await;
            this.update(cx, |this, cx| {
                this.icons = Some(icons);
                this.refilter(cx);
            })
            .ok();
        })
        .detach();
        Self {
            search,
            icons: None,
            visible: Vec::new(),
            symbolic_only: false,
            searcher: Searcher::new(),
            logo: Arc::new(Image::from_bytes(ImageFormat::Svg, LOGO.to_vec())),
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub fn symbolic_only(&self) -> bool {
        self.symbolic_only
    }

    pub fn set_symbolic_only(&mut self, on: bool, cx: &mut Context<Self>) {
        self.symbolic_only = on;
        self.refilter(cx);
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        if let Some(icons) = &self.icons {
            let query = self.search.read(cx).value();
            self.visible = self.searcher.filter(icons, &query, self.symbolic_only);
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        cx.notify();
    }

    fn cell(&self, pos: usize, icon: &Icon, cx: &mut Context<Self>) -> Div {
        let name = SharedString::from(icon.name.clone());
        let glyph: AnyElement = if icon.symbolic && icon.kind == IconKind::Svg {
            svg()
                .external_path(icon.path.to_string_lossy().into_owned())
                .size(px(ICON))
                .text_color(cx.theme().foreground)
                .into_any_element()
        } else {
            img(icon.path.clone())
                .size(px(ICON))
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        };
        let (hover, active) = (cx.theme().list_hover, cx.theme().list_active);
        let (tip, copied) = (name.clone(), name);
        div().size(px(CELL)).p_1().child(
            div()
                .id(("icon", pos))
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(cx.theme().radius_lg)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(active))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .on_click(cx.listener(move |_, _, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied.to_string()));
                    toast(window, cx, Toast::new(format!("Copied {copied}")));
                }))
                .child(glyph),
        )
    }

    fn row(&self, row: usize, cols: usize, cx: &mut Context<Self>) -> Div {
        let (Some(icons), start) = (&self.icons, row * cols) else {
            return div();
        };
        let end = (start + cols).min(self.visible.len());
        let shown = self.visible.get(start..end).unwrap_or_default();
        let cells = shown
            .iter()
            .enumerate()
            .filter_map(|(offset, &ix)| Some((start + offset, icons.get(ix)?)))
            .map(|(pos, icon)| self.cell(pos, icon, cx))
            .collect::<Vec<_>>();
        h_flex().justify_center().children(cells)
    }

    fn grid(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let cols = columns(window.viewport_size().width.as_f32() - GRID_CHROME, CELL);
        let rows = self.visible.len().div_ceil(cols);
        uniform_list(
            "icons",
            rows,
            cx.processor(move |this, range: Range<usize>, _window, cx| {
                range.map(|row| this.row(row, cols, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .flex_1()
        .into_any_element()
    }
}

impl Render for Whisker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let message = match &self.icons {
            None => Some("Loading icons…"),
            Some(icons) if icons.is_empty() => Some("No icons found"),
            Some(_) if self.visible.is_empty() => Some("No matching icons"),
            Some(_) => None,
        };
        let body = match message {
            Some(text) => v_flex()
                .size_full()
                .justify_center()
                .child(EmptyState::new(text).icon(self.logo.clone()))
                .into_any_element(),
            None => self.grid(window, cx),
        };
        v_flex().size_full().px_3().pt_2().child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_never_zero() {
        assert_eq!(columns(0., 64.), 1);
        assert_eq!(columns(63., 64.), 1);
        assert_eq!(columns(-5., 64.), 1);
        assert_eq!(columns(640., 64.), 10);
    }
}
