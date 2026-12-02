use gpui_kit_assets::Assets;
use gpui_linux_look_and_feel::{
    AppWindow, HeaderBar,
    gpui::{AnyView, App, AppContext as _, WindowBounds, WindowOptions, px, size},
    gpui_component::Root,
    init, window_options,
};

#[cfg_attr(not(test), expect(dead_code, reason = "wired up by the grid view"))]
mod search;
#[cfg_attr(not(test), expect(dead_code, reason = "wired up by the grid view"))]
mod theme;

const TITLE: &str = "Whisker";

fn main() {
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            if let Err(e) = init(cx) {
                eprintln!("theme not applied: {e}");
            }
            let options = WindowOptions {
                app_id: Some("whisker".into()),
                window_bounds: Some(WindowBounds::centered(size(px(720.), px(520.)), cx)),
                ..window_options(cx)
            };
            let opened = cx.open_window(options, |window, cx| {
                window.set_window_title(TITLE);
                let content = cx.new(|_| gpui_linux_look_and_feel::gpui::Empty);
                let shell = cx.new(|cx| {
                    AppWindow::new(window, cx)
                        .header(|_, _| HeaderBar::new().title(TITLE))
                        .content(AnyView::from(content))
                });
                cx.new(|cx| Root::new(shell, window, cx))
            });
            if let Err(e) = opened {
                eprintln!("could not open the window: {e}");
                cx.quit();
            }
        });
}
