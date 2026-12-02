use app::{Whisker, bind_search_shortcut};
use gpui_kit_assets::Assets;
use gpui_linux_look_and_feel::{
    AppWindow, HeaderBar, ToggleChip,
    gpui::{
        AnyView, App, AppContext as _, ParentElement as _, Styled as _, WindowBounds,
        WindowOptions, div, px, size,
    },
    gpui_component::Root,
    init, window_options,
};

mod app;
mod search;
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
                let app = cx.new(|cx| Whisker::new(window, cx));
                let search = app.read(cx).search.clone();
                bind_search_shortcut(search.clone(), cx);
                let shell = cx.new(|cx| {
                    // Re-render the header so the chip follows the filter state.
                    cx.observe(&app, |_, _, cx| cx.notify()).detach();
                    let toggled = app.clone();
                    let content = AnyView::from(app.clone());
                    AppWindow::new(window, cx)
                        .header(move |_, cx| {
                            let chip = ToggleChip::new("symbolic", "Symbolic")
                                .selected(app.read(cx).symbolic_only())
                                .on_toggle({
                                    let app = toggled.clone();
                                    move |on, _, cx| {
                                        app.update(cx, |app, cx| app.set_symbolic_only(on, cx))
                                    }
                                });
                            HeaderBar::new()
                                .title(TITLE)
                                .search(search.clone())
                                .end(div().pr_2().child(chip))
                        })
                        .content(content)
                });
                cx.new(|cx| Root::new(shell, window, cx))
            });
            if let Err(e) = opened {
                eprintln!("could not open the window: {e}");
                cx.quit();
            }
        });
}
