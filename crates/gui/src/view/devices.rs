//! The list of devices and the two keys of the selected one.

use super::{Look, icon, picture, row_corners, strong, text};
use crate::app::{App, Job, Note, teeth};
use crate::key::{self, Pair};
use crate::text::{Text, fill};
use bluezdualpair_core::change::Target;
use bluezdualpair_core::hive::Kind;
use bluezdualpair_core::scan::{Device, Status};
use gpui::{
    AnimationExt, Context, Div, FontWeight, IntoElement, Role, SpringAnimation, SpringConfig,
    Stateful, div, prelude::*, px,
};
use gpui_material::{Button, ButtonShape, Icon, LoadingIndicator};

#[derive(Clone, Copy, PartialEq)]
enum Group {
    Differ,
    Match,
    OnlyWindows,
    OnlyLinux,
    LowEnergy,
}

impl Group {
    const ALL: [Self; 5] = [
        Self::Differ,
        Self::Match,
        Self::OnlyWindows,
        Self::OnlyLinux,
        Self::LowEnergy,
    ];

    fn of(status: Status) -> Self {
        match status {
            Status::Differ | Status::WindowsOutdated => Self::Differ,
            Status::Match => Self::Match,
            Status::OnlyWindows => Self::OnlyWindows,
            Status::OnlyLinux => Self::OnlyLinux,
            Status::LowEnergy => Self::LowEnergy,
        }
    }

    fn title(self, t: &Text) -> &'static str {
        match self {
            Self::Differ => t.keys_differ,
            Self::Match => t.keys_match,
            Self::OnlyWindows => t.only_windows,
            Self::OnlyLinux => t.only_linux,
            Self::LowEnergy => t.low_energy,
        }
    }
}

fn hint(status: Status, t: &Text) -> &'static str {
    match status {
        Status::Differ => t.needs_sync,
        Status::WindowsOutdated => t.pair_in_windows_again,
        Status::Match => t.ready,
        Status::OnlyWindows => t.pair_in_linux,
        Status::OnlyLinux => t.pair_in_windows,
        Status::LowEnergy => t.not_supported,
    }
}

pub fn kind_icon(kind: Kind) -> &'static [u8] {
    match kind {
        Kind::Headphones => icon!("headphones"),
        Kind::Speaker => icon!("speaker"),
        Kind::Keyboard => icon!("keyboard"),
        Kind::Mouse => icon!("mouse"),
        Kind::Gamepad => icon!("stadia_controller"),
        Kind::Phone => icon!("smartphone"),
        Kind::Computer => icon!("computer"),
        Kind::Other => icon!("bluetooth"),
    }
}

fn kind_name(kind: Kind, t: &Text) -> &'static str {
    t.kinds[match kind {
        Kind::Headphones => 0,
        Kind::Speaker => 1,
        Kind::Keyboard => 2,
        Kind::Mouse => 3,
        Kind::Gamepad => 4,
        Kind::Phone => 5,
        Kind::Computer => 6,
        Kind::Other => 7,
    }]
}

impl App {
    pub(super) fn devices_page(&self, look: Look, cx: &mut Context<Self>) -> Div {
        let page = div().size_full().flex().gap(px(16.0));
        if look.narrow {
            return if self.device_open {
                page.child(self.scrolling(self.device(look, cx)))
            } else {
                page.child(self.scrolling(self.list(look, cx).px(px(16.0)).pb(px(24.0))))
            };
        }
        page.child(
            div()
                .id("list")
                .flex_none()
                .w(px(320.0))
                .h_full()
                .overflow_y_scroll()
                .child(self.list(look, cx)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .rounded(px(28.0))
                .bg(look.colors.panel)
                .child(self.scrolling(self.device(look, cx))),
        )
    }

    fn list(&self, look: Look, cx: &mut Context<Self>) -> Div {
        let mut list = div().flex().flex_col().gap(px(10.0));
        for group in Group::ALL {
            let rows: Vec<_> = self
                .devices()
                .filter(|(_, device)| Group::of(device.status) == group)
                .map(|(target, device)| (target, device.clone()))
                .collect();
            let Some(last) = rows.len().checked_sub(1) else {
                continue;
            };
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(self.group_title(group, look, cx))
                    .children(rows.iter().enumerate().map(|(place, (target, device))| {
                        self.row(*target, device, (place == 0, place == last), look, cx)
                    })),
            );
        }
        list
    }

    fn group_title(&self, group: Group, look: Look, cx: &mut Context<Self>) -> Div {
        let t = self.text();
        let differing = self.differing();
        let sync =
            (group == Group::Differ && differing.len() > 1 && !self.hibernated()).then(|| {
                let label = if differing.len() == 2 {
                    t.sync_both
                } else {
                    t.sync_all
                };
                div().mr(px(-8.0)).child(
                    Button::text("sync-all", label)
                        .shape(ButtonShape::Square)
                        .disabled(self.busy.is_some())
                        .on_activate(Self::call(cx, move |this, _, cx| {
                            this.start(Job::Sync(differing.clone()), cx)
                        })),
                )
            });
        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(46.0))
            .px(px(16.0))
            .child(strong(14.0, 20.0, look.colors.text_soft).child(group.title(t)))
            .children(sync)
    }

    fn row(
        &self,
        target: Target,
        device: &Device,
        (first, last): (bool, bool),
        look: Look,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (t, colors) = (self.text(), look.colors);
        let name = self.name(device.name.as_deref());
        let busy = self.busy.as_ref().is_some_and(|job| job.changes(target));
        let hint = if busy {
            t.copying
        } else {
            hint(device.status, t)
        };
        // In a narrow window the row opens the device, so none of them stays selected.
        let selected = !look.narrow && self.selected == Some(target);
        let (background, title, soft) = if selected {
            (colors.selected, colors.on_selected, colors.on_selected)
        } else {
            (colors.panel, colors.text, colors.text_soft)
        };
        let (windows, linux) = teeth(target);
        let badge = match device.status {
            Status::LowEnergy => None,
            Status::Match => Some((Some(windows), Some(windows))),
            Status::Differ | Status::WindowsOutdated => Some((Some(windows), Some(linux))),
            Status::OnlyWindows => Some((Some(windows), None)),
            Status::OnlyLinux => Some((None, Some(linux))),
        };
        row_corners(div(), first || selected, last || selected)
            .id(gpui::SharedString::from(format!(
                "{} {}",
                target.adapter, target.device
            )))
            .debug_selector(|| format!("device {}", target.device))
            .role(Role::Button)
            .aria_label(format!("{name}, {hint}"))
            .aria_selected(selected)
            .focusable()
            .tab_index(0)
            .cursor_pointer()
            .flex()
            .items_center()
            .h(px(72.0))
            .px(px(13.0))
            .gap(px(16.0))
            .bg(background)
            .border_3()
            .border_color(background)
            .when(!selected, |row| {
                row.hover(|style| {
                    style
                        .bg(colors.panel_hover)
                        .border_color(colors.panel_hover)
                })
            })
            .focus_visible(|style| style.border_color(colors.linux))
            .on_click(cx.listener(move |this, _, _, cx| this.select(target, cx)))
            .child(picture(kind_icon(device.kind), 24.0, title))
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
                            .child(name),
                    )
                    .child(text(14.0, 20.0, soft).truncate().child(hint)),
            )
            .children(
                badge.map(|(windows, linux)| {
                    key::badge(windows, linux, soft, title, colors.outline)
                }),
            )
    }

    fn device(&self, look: Look, cx: &mut Context<Self>) -> Div {
        let Some((target, device)) = self.selected_device() else {
            return div();
        };
        let (t, colors) = (self.text(), look.colors);
        let radio = match device.status {
            Status::LowEnergy => "Bluetooth Low Energy",
            _ => "Bluetooth Classic",
        };
        let (title, line) = if look.narrow {
            (26.0, 32.0)
        } else {
            (32.0, 40.0)
        };
        let page = div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                strong(title, line, colors.text)
                    .truncate()
                    .child(self.name(device.name.as_deref())),
            )
            .child(
                text(14.0, 20.0, colors.text_soft)
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .pt(px(4.0))
                    .child(format!("{}, {radio}", kind_name(device.kind, t)))
                    .child(target.device.to_string()),
            )
            .children(self.keys(target, device, look))
            .child(self.advice(target, device, look, cx).pt(px(28.0)));
        if look.narrow {
            div().px(px(16.0)).pb(px(16.0)).child(
                page.px(px(20.0))
                    .py(px(20.0))
                    .rounded(px(28.0))
                    .bg(colors.panel),
            )
        } else {
            page.p(px(32.0))
        }
    }

    fn keys(
        &self,
        target: Target,
        device: &Device,
        look: Look,
    ) -> Option<impl IntoElement + use<>> {
        let t = self.text();
        let (windows, linux) = teeth(target);
        let (windows, linux) = match device.status {
            Status::LowEnergy => return None,
            Status::OnlyWindows => (Some(windows), None),
            Status::OnlyLinux => (None, Some(linux)),
            _ => (Some(windows), Some(linux)),
        };
        let pair = Pair {
            windows,
            linux,
            linux_ready: match device.status {
                Status::Match => true,
                Status::Differ => {
                    !self.hibernated() && !matches!(self.note, Some(Note::Failed(..)))
                }
                _ => false,
            },
            no_windows: t.no_windows_key,
            no_linux: t.no_linux_key,
            scale: if look.narrow { 0.65 } else { 1.0 },
        };
        let closed = if device.status == Status::Match {
            1.0
        } else {
            0.0
        };
        let colors = look.colors;
        // The expressive default spatial spring of Material 3.
        let spring = SpringConfig::new(380.0, 31.2, 1.0);
        let id = gpui::SharedString::from(format!("keys {} {}", target.adapter, target.device));
        Some(
            div()
                .pt(px(if look.narrow { 24.0 } else { 32.0 }))
                .child(div().with_spring(
                    id,
                    SpringAnimation::new(spring).to(closed),
                    move |keys, closed: f32| keys.child(pair.draw(closed, colors)),
                )),
        )
    }

    /// What the state of the keys means and what to do about it.
    fn advice(&self, target: Target, device: &Device, look: Look, cx: &mut Context<Self>) -> Div {
        let t = self.text();
        if let Some(job) = self.busy.as_ref().filter(|job| job.changes(target)) {
            let title = match job {
                Job::Restore(..) => t.restoring_title,
                _ => t.syncing_title,
            };
            return div()
                .flex()
                .items_start()
                .gap(px(20.0))
                .child(
                    div()
                        .flex_none()
                        .child(LoadingIndicator::new("working", title).size(px(48.0))),
                )
                .child(self.words(title, t.working_body.into(), look).flex_1());
        }
        if let Some(failure) = self.failure(look) {
            return failure_block(failure, self.failure_actions(look, cx));
        }
        let named = |sentence| self.about(device, sentence);
        let must_restart = matches!(
            device.status,
            Status::Differ | Status::WindowsOutdated | Status::OnlyLinux
        );
        if self.hibernated() && must_restart {
            return self.hibernated_advice(target, device.status, look, cx);
        }
        match device.status {
            Status::Differ => self
                .words(t.differ_title, t.differ_body.into(), look)
                .child(
                    Self::actions(look)
                        .pt(px(20.0))
                        .child(self.main_button(
                            "sync",
                            t.sync,
                            icon!("key"),
                            Job::Sync(vec![target]),
                            look,
                            cx,
                        ))
                        .child(text(14.0, 20.0, look.colors.text_soft).child(
                            if self.note == Some(Note::Cancelled) {
                                t.cancelled
                            } else {
                                t.sync_note
                            },
                        )),
                )
                .child(
                    text(14.0, 20.0, look.colors.text_soft)
                        .max_w(px(680.0))
                        .pt(px(20.0))
                        .child(t.recent_linux),
                )
                .child(div().flex().ml(px(-12.0)).child(self.order_link(cx))),
            Status::Match => {
                let backup = self.newest_backup(target).map(str::to_owned);
                let mut body = named(t.match_body);
                if backup.is_some() {
                    body = format!("{body} {}", t.match_backup);
                }
                self.words(t.match_title, body, look)
                    .children(backup.map(|id| {
                        Self::actions(look)
                            .pt(px(20.0))
                            .child(
                                Self::second_button("restore", t.restore_old)
                                    .leading_icon(Icon::svg_data(icon!("undo")))
                                    .disabled(self.busy.is_some())
                                    .on_activate(Self::call(cx, move |this, _, cx| {
                                        this.start(Job::Restore(id.clone(), target), cx)
                                    })),
                            )
                            .child(self.quiet_note(look))
                    }))
            }
            Status::WindowsOutdated => self
                .words(t.outdated_title, named(t.outdated_body), look)
                .child(self.order_button(look, cx)),
            Status::OnlyLinux => self
                .words(t.only_linux_title, named(t.only_linux_body), look)
                .child(self.order_button(look, cx)),
            Status::OnlyWindows => self
                .words(t.only_windows_title, named(t.only_windows_body), look)
                .child(self.order_button(look, cx)),
            Status::LowEnergy => self.words(t.low_energy_title, t.low_energy_body.into(), look),
        }
    }

    /// A sentence with the name of the device in it.
    fn about(&self, device: &Device, sentence: &str) -> String {
        match device.name.as_deref().map(str::trim) {
            Some(name) if !name.is_empty() => fill(sentence, "name", name),
            _ => {
                let sentence = fill(sentence, "name", self.text().this_device);
                let mut letters = sentence.chars();
                letters.next().map_or_else(String::new, |first| {
                    first.to_uppercase().chain(letters).collect()
                })
            }
        }
    }

    fn hibernated_advice(
        &self,
        target: Target,
        status: Status,
        look: Look,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = self.text();
        div()
            .flex()
            .flex_col()
            .child(Self::notice(
                look,
                icon!("warning"),
                look.colors.text,
                t.hibernated_title,
                t.hibernated_body,
            ))
            .child(
                Self::actions(look)
                    .pt(px(20.0))
                    .child(self.main_button(
                        "scan-again",
                        t.scan_again,
                        icon!("refresh"),
                        Job::Scan,
                        look,
                        cx,
                    ))
                    .when(status == Status::Differ, |row| {
                        row.child(
                            Button::text("sync", t.sync_anyway)
                                .shape(ButtonShape::Square)
                                .disabled(self.busy.is_some())
                                .on_activate(Self::call(cx, move |this, _, cx| {
                                    this.start(Job::Sync(vec![target]), cx)
                                })),
                        )
                    })
                    .child(self.quiet_note(look)),
            )
    }

    fn words(&self, title: &'static str, body: String, look: Look) -> Div {
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .child(strong(22.0, 28.0, look.colors.text).child(title))
            .child(super::paragraph(look, body).pt(px(8.0)))
    }

    /// Says that a cancelled password changed nothing. Empty the rest of the time.
    fn quiet_note(&self, look: Look) -> Div {
        text(14.0, 20.0, look.colors.text_soft).when(self.note == Some(Note::Cancelled), |note| {
            note.child(self.text().cancelled)
        })
    }

    fn order_button(&self, look: Look, cx: &mut Context<Self>) -> Div {
        Self::actions(look).pt(px(20.0)).child(
            Self::second_button("order", self.text().show_order)
                .on_activate(Self::call(cx, |this, _, cx| this.open_order(cx))),
        )
    }
}

fn failure_block(failure: Div, actions: Option<Div>) -> Div {
    div()
        .flex()
        .flex_col()
        .child(failure)
        .children(actions.map(|actions| actions.pt(px(20.0))))
}
