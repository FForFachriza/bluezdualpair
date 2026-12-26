//! The pages for when there is no list of devices to show.

use super::{Look, heading, icon, panel, paragraph, picture, row_color, row_corners, strong, text};
use crate::app::{App, Job, Note};
use bluezdualpair_core::scan::{Reason, partition_name};
use gpui::{Context, Div, Hsla, PathBuilder, Stateful, canvas, div, point, prelude::*, px};
use gpui_material::LoadingIndicator;

impl App {
    /// Before the first scan is done: it is running, was cancelled, or failed.
    pub(super) fn before_scan(&self, look: Look, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.text();
        if self.busy.is_some() {
            return self.scrolling(
                panel(look)
                    .gap(px(8.0))
                    .child(
                        div().pb(px(16.0)).child(
                            LoadingIndicator::new("reading", t.reading_title).size(px(64.0)),
                        ),
                    )
                    .child(heading(look, t.reading_title))
                    .child(paragraph(look, t.reading_body)),
            );
        }
        if let Some(failure) = self.failure(look) {
            return self.scrolling(
                panel(look)
                    .child(failure)
                    .children(self.failure_actions(look, cx).map(|row| row.pt(px(24.0)))),
            );
        }
        self.scrolling(
            panel(look)
                .child(picture(icon!("lock"), 48.0, look.colors.text_soft))
                .child(heading(look, t.locked_title).pt(px(20.0)))
                .child(paragraph(look, t.locked_body).pt(px(8.0)))
                .child(Self::actions(look).pt(px(32.0)).child(self.main_button(
                    "scan",
                    t.scan,
                    icon!("refresh"),
                    Job::Scan,
                    look,
                    cx,
                ))),
        )
    }

    pub(super) fn pairing_order(&self, look: Look, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.text();
        // Opened from a device, there are devices to go back to.
        let from_device = self.devices().next().is_some();
        let body = if from_device {
            t.order_body.to_owned()
        } else {
            format!("{} {}", t.order_none, t.order_body)
        };
        let action = if from_device {
            Self::second_button("done", t.back)
                .leading_icon(gpui_material::Icon::svg_data(icon!("arrow_back")))
                .on_activate(Self::call(cx, |this, _, cx| this.back(cx)))
        } else {
            self.main_button("scan", t.scan, icon!("refresh"), Job::Scan, look, cx)
        };
        self.scrolling(
            panel(look)
                .child(heading(look, t.order_title))
                .child(paragraph(look, body).pt(px(8.0)))
                .child(if look.narrow {
                    self.tall_route(look).mt(px(24.0))
                } else {
                    self.wide_route(look).mt(px(32.0))
                })
                .children(self.failure(look).map(|failure| failure.mt(px(24.0))))
                .child(Self::actions(look).pt(px(32.0)).child(action).child(
                    text(14.0, 20.0, look.colors.text_soft).child(
                        if self.note == Some(Note::Cancelled) {
                            t.cancelled
                        } else {
                            t.order_later
                        },
                    ),
                )),
        )
    }

    /// The icon and words of the three stops, in the order to do them.
    fn stops(&self) -> [(&'static [u8], &'static str, &'static str); 3] {
        let t = self.text();
        [
            (icon!("bluetooth"), t.order_pair, t.order_pair_note),
            (icon!("bluetooth"), t.order_again, t.order_again_note),
            (icon!("key"), t.order_sync, t.order_sync_note),
        ]
    }

    /// Windows above Linux, the route runs from left to right.
    fn wide_route(&self, look: Look) -> Div {
        const LANE: f32 = 112.0;
        const LOWER: f32 = 160.0;
        // Where the stops start, as a part of the width.
        const AT: [f32; 3] = [0.10, 0.43, 0.745];
        // From the left edge of a stop to the end of its words.
        const STOP: f32 = 176.0;
        // The route ends this far before the next stop.
        const NEAR: f32 = 14.0;
        let colors = look.colors;
        let lane = |name: &'static str, top: f32| {
            div()
                .absolute()
                .top(px(top))
                .w_full()
                .h(px(LANE))
                .rounded(px(16.0))
                .bg(row_color(look))
                .child(
                    strong(14.0, 20.0, colors.text_soft)
                        .px(px(20.0))
                        .pt(px(14.0))
                        .child(name),
                )
        };
        // Where the route between two stops turns, as a part of the width plus a distance.
        const TURN: f32 = (STOP - NEAR) / 2.0 - 12.0;
        let restart = |from: f32, to: f32| {
            text(14.0, 20.0, colors.text_soft)
                .absolute()
                .top(px(126.0))
                .left(gpui::relative((from + to) / 2.0))
                .pl(px(TURN + 12.0))
                .child(self.text().order_restart)
        };
        let line = colors.outline;
        let route = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let width = f32::from(bounds.size.width);
                let (low, high) = (LOWER + LANE / 2.0, LANE / 2.0);
                for (from, to, start, end) in [(AT[0], AT[1], low, high), (AT[1], AT[2], high, low)]
                {
                    let (left, right) = (from * width + STOP, to * width - NEAR);
                    let turn = (from + to) / 2.0 * width + TURN;
                    corner_line(
                        bounds.origin,
                        &[(left, start), (turn, start), (turn, end), (right, end)],
                        line,
                        window,
                    );
                }
            },
        )
        .absolute()
        .size_full();
        let stops = self.stops();
        div()
            .relative()
            .w_full()
            .h(px(LOWER + LANE))
            .child(lane("Windows", 0.0))
            .child(lane("Linux", LOWER))
            .child(route)
            .child(restart(AT[0], AT[1]))
            .child(restart(AT[1], AT[2]))
            .children((0..3).map(|i| {
                let (icon, name, note) = stops[i];
                let top = if i == 1 { 28.0 } else { LOWER + 28.0 };
                div()
                    .absolute()
                    .top(px(top))
                    .left(gpui::relative(AT[i]))
                    .flex()
                    .items_center()
                    .h(px(56.0))
                    .gap(px(14.0))
                    .child(mark(icon, i == 2, look))
                    .child(stop_words(name, note, look))
            }))
    }

    /// Linux next to Windows, the route runs from top to bottom.
    fn tall_route(&self, look: Look) -> Div {
        const HEIGHT: f32 = 420.0;
        const TOPS: [f32; 3] = [56.0, 176.0, 308.0];
        let colors = look.colors;
        let lane = |name: &'static str| {
            div().flex_1().rounded(px(16.0)).bg(colors.panel).child(
                strong(14.0, 20.0, colors.text_soft)
                    .px(px(16.0))
                    .pt(px(16.0))
                    .child(name),
            )
        };
        let line = colors.outline;
        let route = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let right = f32::from(bounds.size.width) / 2.0 + 4.0 + 16.0;
                let middle = |i: usize| TOPS[i] + 24.0;
                for points in [
                    [
                        (76.0, middle(0)),
                        (right + 24.0, middle(0)),
                        (right + 24.0, TOPS[1] - 12.0),
                    ],
                    [
                        (right - 12.0, middle(1)),
                        (40.0, middle(1)),
                        (40.0, TOPS[2] - 12.0),
                    ],
                ] {
                    corner_line(bounds.origin, &points, line, window);
                }
            },
        )
        .absolute()
        .size_full();
        let stops = self.stops();
        div()
            .relative()
            .flex()
            .gap(px(8.0))
            .h(px(HEIGHT))
            .child(lane("Linux"))
            .child(lane("Windows"))
            .child(route)
            .children((0..3).map(|i| {
                let (icon, name, note) = stops[i];
                div()
                    .absolute()
                    .top(px(TOPS[i]))
                    .when(i == 1, |stop| stop.left(gpui::relative(0.5)).pl(px(20.0)))
                    .when(i != 1, |stop| stop.left(px(16.0)))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(mark(icon, i == 2, look))
                    .child(stop_words(name, note, look))
            }))
    }

    pub(super) fn windows_missing(&self, look: Look, cx: &mut Context<Self>) -> Stateful<Div> {
        let (t, colors) = (self.text(), look.colors);
        let skipped = self.answer.iter().flat_map(|a| &a.report.skipped);
        let skipped: Vec<_> = skipped.collect();
        let last = skipped.len().saturating_sub(1);
        let rows = skipped.iter().enumerate().map(|(place, partition)| {
            let (icon, reason) = match &partition.reason {
                Reason::Bitlocker => (icon!("lock"), t.locked_by_bitlocker),
                Reason::NoWindows => (icon!("hard_drive"), t.no_windows_folder),
                Reason::Failed(_) => (icon!("error"), t.unreadable),
            };
            row_corners(div(), place == 0, place == last)
                .flex()
                .items_center()
                .gap(px(16.0))
                .min_h(px(64.0))
                .px(px(20.0))
                .py(px(8.0))
                .bg(row_color(look))
                .child(picture(icon, 24.0, colors.text))
                .child(
                    div()
                        .flex_1()
                        .child(
                            strong(16.0, 24.0, colors.text)
                                .child(partition_name(&partition.device)),
                        )
                        .child(text(14.0, 20.0, colors.text_soft).child(size_name(partition.size))),
                )
                .child(text(14.0, 20.0, colors.text_soft).child(reason))
        });
        let help = [
            (t.bitlocker_title, t.bitlocker_body),
            (t.other_drive_title, t.other_drive_body),
        ]
        .map(|(title, body)| {
            div()
                .child(strong(16.0, 24.0, colors.text).child(title))
                .child(text(14.0, 20.0, colors.text_soft).pt(px(2.0)).child(body))
        });
        // The help sits next to the list only when both have room.
        let together = !look.narrow && look.width >= 1000.0 && !skipped.is_empty();
        let list = div().flex().flex_col().gap(px(2.0)).children(rows);
        let help = div().flex().flex_col().gap(px(24.0)).children(help);
        self.scrolling(
            panel(look)
                .child(heading(look, t.missing_title))
                .child(
                    paragraph(
                        look,
                        if skipped.is_empty() {
                            t.missing_none
                        } else {
                            t.missing_body
                        },
                    )
                    .pt(px(8.0)),
                )
                .child(
                    div()
                        .flex()
                        .pt(px(24.0))
                        .when(together, |both| both.gap(px(48.0)).items_start())
                        .when(!together, |both| both.flex_col().gap(px(24.0)))
                        .when(!skipped.is_empty(), |both| {
                            both.child(list.when(together, |list| list.flex_1()))
                        })
                        .child(help.when(together, |help| help.w(px(360.0)).flex_none())),
                )
                .children(self.failure(look).map(|failure| failure.mt(px(24.0))))
                .child(
                    Self::actions(look)
                        .pt(px(32.0))
                        .child(self.main_button(
                            "scan",
                            t.scan_again,
                            icon!("refresh"),
                            Job::Scan,
                            look,
                            cx,
                        ))
                        .when(self.note == Some(Note::Cancelled), |row| {
                            row.child(text(14.0, 20.0, colors.text_soft).child(t.cancelled))
                        }),
                ),
        )
    }
}

/// The square of one stop. The last one is where this app does its part.
fn mark(icon: &'static [u8], main: bool, look: Look) -> Div {
    let (background, color) = if main {
        (look.colors.linux, look.colors.on_linux)
    } else {
        (look.colors.mark, look.colors.text)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(48.0))
        .rounded(px(14.0))
        .bg(background)
        .child(picture(icon, 24.0, color))
}

fn stop_words(name: &'static str, note: &'static str, look: Look) -> Div {
    div()
        .child(strong(16.0, 24.0, look.colors.text).child(name))
        .child(text(14.0, 20.0, look.colors.text_soft).child(note))
}

/// A line through these points with round corners.
fn corner_line(
    origin: gpui::Point<gpui::Pixels>,
    points: &[(f32, f32)],
    color: Hsla,
    window: &mut gpui::Window,
) {
    const ROUND: f32 = 12.0;
    let at = |(x, y): (f32, f32)| origin + point(px(x), px(y));
    let mut path = PathBuilder::stroke(px(2.0));
    path.move_to(at(points[0]));
    for corner in points.windows(3) {
        let [before, turn, after] = [corner[0], corner[1], corner[2]];
        let near = |to: (f32, f32)| {
            let (dx, dy) = (to.0 - turn.0, to.1 - turn.1);
            let part = ROUND / dx.hypot(dy).max(ROUND);
            at((turn.0 + dx * part, turn.1 + dy * part))
        };
        path.line_to(near(before));
        path.curve_to(near(after), at(turn));
    }
    path.line_to(at(points[points.len() - 1]));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// Like the box of the drive says it: 1 GB is a billion bytes.
fn size_name(bytes: u64) -> String {
    let size = bytes as f64;
    if size >= 1e12 {
        format!("{:.1} TB", size / 1e12)
    } else if size >= 1e9 {
        format!("{:.0} GB", size / 1e9)
    } else {
        format!("{:.0} MB", size / 1e6)
    }
}
