//! The window. Everything that needs root runs in the command line tool, see `helper`.

mod app;
mod gpu;
mod helper;
mod key;
#[cfg(any(test, feature = "demo"))]
mod sample;
mod settings;
#[cfg(test)]
mod tests;
mod text;
mod theme;
mod view;

use app::App;
use gpui::{AppContext, Bounds, QuitMode, TaskExt, WindowBounds, WindowOptions, px, size};
use gpui_material::MaterialRoot;
use gpui_material::theme::Appearance;
use settings::Settings;

fn main() {
    gpu::use_the_display_card();
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx| {
            if let Err(error) = cx.text_system().add_fonts(theme::fonts()) {
                eprintln!("bluezdualpair: could not load the fonts: {error}");
            }
            gpui_material::init(theme::current(Appearance::Dark).0, cx);
            cx.bind_keys(app::keys());
            let bounds = Bounds::centered(None, size(px(1120.0), px(760.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(360.0), px(560.0))),
                app_id: Some("bluezdualpair".into()),
                ..Default::default()
            };
            MaterialRoot::open_window(options, cx, |window, cx| {
                window.set_window_title("BluezDualPair");
                cx.new(|cx| {
                    App::watch_theme(window, cx);
                    open(window, cx)
                })
            })
            .detach_and_log_err(cx);
        });
}

fn open(window: &mut gpui::Window, cx: &mut gpui::Context<App>) -> App {
    #[cfg(feature = "demo")]
    if let Ok(scene) = std::env::var("DEMO") {
        return demo(&scene, window, cx);
    }
    App::new(helper::system(), Settings::load(), true, window, cx)
}

/// `DEMO` is the scene, `DEMO_PAGE` the page and `DEMO_DEVICE` the device to open.
#[cfg(feature = "demo")]
fn demo(scene: &str, window: &mut gpui::Window, cx: &mut gpui::Context<App>) -> App {
    let word = |name: &str| std::env::var(name).unwrap_or_default();
    let mut app = App::new(
        sample::helper(scene, Default::default()),
        Settings::default(),
        false,
        window,
        cx,
    );
    match word("DEMO_PAGE").as_str() {
        "backups" => app.open_page(app::Page::Backups, cx),
        "settings" => app.open_page(app::Page::Settings, cx),
        "order" => app.open_order(cx),
        "limit" => {
            app.open_page(app::Page::Settings, cx);
            app.open_dialog(app::Ask::Limit, window, cx);
        }
        _ => {}
    }
    if let Some(last) = word("DEMO_DEVICE").chars().next() {
        app.selected = Some(sample::target(match last {
            'k' => sample::KEYBOARD,
            'm' => sample::MOUSE,
            'g' => sample::GAMEPAD,
            _ => sample::HEADPHONES,
        }));
        app.device_open = true;
        if matches!(scene, "error" | "slow-sync") {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(300))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    let job = app::Job::Sync(vec![sample::target(sample::HEADPHONES)]);
                    this.start(job, cx);
                });
            })
            .detach();
        }
    }
    app
}
