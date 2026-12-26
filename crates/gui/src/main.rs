//! Test screen for GPUI: the device list and the two keys, with sample devices.
//! Nothing here reads or changes a Bluetooth key yet.

mod gpu;
mod key;
mod theme;

use gpui::{
    AnimationExt, App, Bounds, Context, Div, FontFeatures, FontWeight, IntoElement, QuitMode,
    Render, Role, SharedString, SpringAnimation, SpringConfig, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, size,
};
use gpui_material::theme::Appearance;
use gpui_material::{Button, ButtonShape, ControlSize, Icon, MaterialRoot, material_theme};
use key::Teeth;
use std::sync::Arc;
use theme::Palette;

macro_rules! icon {
    ($name:literal) => {
        include_bytes!(concat!("../icons/", $name, ".svg"))
    };
}

struct Device {
    name: SharedString,
    kind: SharedString,
    address: SharedString,
    icon: &'static [u8],
    windows: Option<Teeth>,
    linux: Teeth,
    synced: bool,
}

impl Device {
    fn group(&self) -> Group {
        match (self.windows, self.synced) {
            (None, _) => Group::OnlyLinux,
            (_, true) => Group::Match,
            (_, false) => Group::Differ,
        }
    }

    fn linux_now(&self) -> Teeth {
        match self.windows {
            Some(windows) if self.synced => windows,
            _ => self.linux,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Group {
    Differ,
    Match,
    OnlyLinux,
}

impl Group {
    const ALL: [Self; 3] = [Self::Differ, Self::Match, Self::OnlyLinux];

    fn title(self) -> &'static str {
        match self {
            Self::Differ => "Keys differ",
            Self::Match => "Keys match",
            Self::OnlyLinux => "Not paired in Windows",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Differ => "Needs a sync",
            Self::Match => "Ready in both",
            Self::OnlyLinux => "Pair it in Windows",
        }
    }
}

struct Devices {
    devices: Vec<Device>,
    selected: usize,
}

impl Devices {
    fn new() -> Self {
        let device = |seed, name: &str, kind: &str, address: &str, icon, windows, synced| Device {
            name: name.to_owned().into(),
            kind: format!("{kind}, Bluetooth Classic").into(),
            address: address.to_owned().into(),
            icon,
            windows: if windows {
                Some(Teeth::from_seed(seed))
            } else {
                None
            },
            linux: Teeth::from_seed(!seed),
            synced,
        };
        Self {
            devices: vec![
                device(
                    3,
                    "Space Travel 2",
                    "Headphones",
                    "00:00:5E:00:53:0A",
                    icon!("headphones"),
                    true,
                    false,
                ),
                device(
                    11,
                    "Keychron K3",
                    "Keyboard",
                    "00:00:5E:00:53:1B",
                    icon!("keyboard"),
                    true,
                    false,
                ),
                device(
                    23,
                    "MX Master 3S",
                    "Mouse",
                    "00:00:5E:00:53:2C",
                    icon!("mouse"),
                    true,
                    true,
                ),
                device(
                    42,
                    "8BitDo Ultimate",
                    "Game controller",
                    "00:00:5E:00:53:3D",
                    icon!("stadia_controller"),
                    false,
                    false,
                ),
            ],
            selected: 0,
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index;
        cx.notify();
    }

    fn set_synced(&mut self, synced: bool, cx: &mut Context<Self>) {
        self.devices[self.selected].synced = synced;
        cx.notify();
    }

    fn list(&self, colors: Palette, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(320.0))
            .gap(px(10.0))
            .children(Group::ALL.into_iter().filter_map(|group| {
                let rows: Vec<usize> = (0..self.devices.len())
                    .filter(|&i| self.devices[i].group() == group)
                    .collect();
                let last = rows.len().checked_sub(1)?;
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            text(14.0, 20.0, colors.text_soft)
                                .font_weight(FontWeight::MEDIUM)
                                .px(px(16.0))
                                .pt(px(14.0))
                                .pb(px(12.0))
                                .child(group.title()),
                        )
                        .children(rows.into_iter().enumerate().map(|(place, index)| {
                            self.row(index, place == 0, place == last, colors, cx)
                        })),
                )
            }))
    }

    fn row(
        &self,
        index: usize,
        first: bool,
        last: bool,
        colors: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let device = &self.devices[index];
        let selected = index == self.selected;
        let corner = |outer: bool| px(if outer || selected { 16.0 } else { 4.0 });
        let (background, title, soft) = if selected {
            (colors.selected, colors.on_selected, colors.on_selected)
        } else {
            (colors.panel, colors.text, colors.text_soft)
        };
        div()
            .id(("device", index))
            .role(Role::Button)
            .aria_label(format!("{}, {}", device.name, device.group().hint()))
            .aria_selected(selected)
            .focusable()
            .tab_index(0)
            .cursor_pointer()
            .flex()
            .items_center()
            .h(px(72.0))
            .px(px(14.0))
            .gap(px(16.0))
            .rounded_t(corner(first))
            .rounded_b(corner(last))
            .bg(background)
            .border_2()
            .border_color(background)
            .when(!selected, |row| {
                row.hover(|style| {
                    style
                        .bg(colors.panel_hover)
                        .border_color(colors.panel_hover)
                })
            })
            .focus_visible(|style| style.border_color(colors.linux))
            .on_click(cx.listener(move |this, _, _, cx| this.select(index, cx)))
            .child(
                Icon::svg_data(device.icon)
                    .size(px(24.0))
                    .color_override(title),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        text(16.0, 24.0, title)
                            .font_weight(if selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .truncate()
                            .child(device.name.clone()),
                    )
                    .child(
                        text(14.0, 20.0, soft)
                            .truncate()
                            .child(device.group().hint()),
                    ),
            )
            .child(key::badge(
                device.windows,
                Some(device.linux_now()),
                soft,
                title,
                colors.outline,
            ))
    }

    fn detail(&self, colors: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let device = &self.devices[self.selected];
        let (heading, body) = match device.group() {
            Group::Differ => (
                "The two keys are different",
                "Linux can’t connect to this device until its key matches the one in Windows. Syncing copies the Windows key and backs up the old one.".to_owned(),
            ),
            Group::Match => (
                "Both keys match",
                format!("Turn on {} and it should connect without pairing again. The old Linux key is in Backups.", device.name),
            ),
            Group::OnlyLinux => (
                "Windows has no key yet",
                format!("Restart into Windows and pair {} there. Then come back and sync.", device.name),
            ),
        };
        let content = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(760.0))
            .child(
                text(32.0, 40.0, colors.text)
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(device.name.clone()),
            )
            .child(
                text(14.0, 20.0, colors.text_soft)
                    .flex()
                    .justify_between()
                    .pt(px(4.0))
                    .child(device.kind.clone())
                    .child(device.address.clone()),
            )
            .child(div().pt(px(32.0)).children(device.windows.map(|windows| {
                let linux = device.linux;
                let closed = if device.synced { 1.0 } else { 0.0 };
                // The expressive default spatial spring of Material 3.
                let spring = SpringConfig::new(380.0, 31.2, 1.0);
                div().with_spring(
                    ("keys", self.selected),
                    SpringAnimation::new(spring).to(closed),
                    move |keys, closed: f32| keys.child(key::pair(windows, linux, closed, colors)),
                )
            })))
            .child(
                text(22.0, 28.0, colors.text)
                    .font_weight(FontWeight::MEDIUM)
                    .pt(px(28.0))
                    .child(heading),
            )
            .child(
                text(16.0, 24.0, colors.text_soft)
                    .max_w(px(672.0))
                    .pt(px(8.0))
                    .child(body),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.0))
                    .pt(px(20.0))
                    .children(self.action(device.group(), cx))
                    .when(device.group() == Group::Differ, |row| {
                        row.child(
                            text(14.0, 20.0, colors.text_soft)
                                .child("Bluetooth restarts for a moment"),
                        )
                    }),
            );
        div()
            .id("detail")
            .flex_1()
            .min_w_0()
            .p(px(32.0))
            .rounded(px(28.0))
            .bg(colors.panel)
            .overflow_y_scroll()
            .child(content)
    }

    fn action(&self, group: Group, cx: &mut Context<Self>) -> Option<Button> {
        let this = cx.entity();
        let set = move |synced| {
            let this = this.clone();
            move |_: &mut Window, cx: &mut App| {
                this.update(cx, |this, cx| this.set_synced(synced, cx))
            }
        };
        match group {
            Group::Differ => Some(
                Button::filled("sync", "Sync from Windows")
                    .size(ControlSize::Medium)
                    .leading_icon(Icon::svg_data(icon!("key").as_slice()))
                    .on_activate(set(true)),
            ),
            Group::Match => Some(
                Button::tonal("restore", "Restore old key")
                    .shape(ButtonShape::Square)
                    .height(px(48.0))
                    .leading_icon(Icon::svg_data(icon!("undo").as_slice()))
                    .on_activate(set(false)),
            ),
            Group::OnlyLinux => None,
        }
    }
}

fn text(size: f32, line: f32, color: gpui::Hsla) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(line))
        .text_color(color)
}

impl Render for Devices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = Palette::new(material_theme(cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.surface)
            .font_family(theme::FONT)
            .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
            .child(
                text(20.0, 24.0, colors.text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .p(px(24.0))
                    .child("BluezDualPair"),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(16.0))
                    .px(px(24.0))
                    .pb(px(24.0))
                    .pt(px(8.0))
                    .child(self.list(colors, cx))
                    .child(self.detail(colors, cx)),
            )
    }
}

fn main() {
    gpu::use_the_display_card();
    #[cfg(feature = "measure")]
    let start = std::time::Instant::now();
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            if let Err(error) = cx.text_system().add_fonts(theme::fonts()) {
                eprintln!("bluezdualpair: could not load the fonts: {error}");
            }
            let theme = theme::system().unwrap_or_else(|| theme::brass(Appearance::Dark));
            gpui_material::init(theme, cx);
            let bounds = Bounds::centered(None, size(px(1120.0), px(720.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(900.0), px(600.0))),
                app_id: Some("bluezdualpair".into()),
                ..Default::default()
            };
            MaterialRoot::open_window(options, cx, move |_window, cx| {
                let view = cx.new(|_| Devices::new());
                #[cfg(feature = "measure")]
                measure(start, &view, _window, cx);
                view
            })
            .detach_and_log_err(cx);
        });
}

#[cfg(feature = "measure")]
fn measure(
    start: std::time::Instant,
    view: &gpui::Entity<Devices>,
    window: &mut Window,
    cx: &mut App,
) {
    window.on_next_frame(move |window, _| {
        window.on_next_frame(move |_, _| eprintln!("first frame after {:?}", start.elapsed()));
    });
    if std::env::var_os("PLAY").is_some() {
        view.update(cx, |_, cx| {
            cx.spawn(async move |view, cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(1200))
                        .await;
                    let step = view.update(cx, |this, cx| {
                        let synced = this.devices[this.selected].synced;
                        this.set_synced(!synced, cx);
                    });
                    if step.is_err() {
                        break;
                    }
                }
            })
            .detach();
        });
    }
}
