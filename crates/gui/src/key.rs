//! The two keys. Their teeth come from a number per device, never from the real key.

use crate::theme::Palette;
use gpui::{
    Bounds, Hsla, PathBuilder, Pixels, Point, Window, canvas, div, point, prelude::*, px, quad,
    size, transparent_black,
};

const TEETH: usize = 11;

/// How deep each tooth is cut, from 0 to 4.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Teeth([f32; TEETH]);

impl Teeth {
    pub fn from_seed(mut seed: u64) -> Self {
        let mut last = 2;
        Self(std::array::from_fn(|_| {
            // SplitMix64
            seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut n = seed;
            n = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            n = (n ^ (n >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            n ^= n >> 31;
            // Never the same depth twice in a row, a flat stretch looks like no key.
            let step = 1 + (n % 4) as usize;
            last = (last + step) % 5;
            last as f32
        }))
    }

    fn towards(self, other: Self, amount: f32) -> Self {
        Self(std::array::from_fn(|i| {
            self.0[i] + (other.0[i] - self.0[i]) * amount
        }))
    }

    /// How many depths the two edges have to stay apart so no tooth runs into the other key.
    fn gap(self, linux: Self) -> f32 {
        self.0
            .iter()
            .zip(linux.0)
            .map(|(windows, linux)| windows - linux)
            .fold(0.0, f32::max)
    }

    /// Corners of the cut edge from left to right: half of a tooth is flat, half is slope.
    fn edge(self, width: f32, step: f32) -> impl DoubleEndedIterator<Item = (f32, f32)> {
        let pitch = width / TEETH as f32;
        (0..TEETH).flat_map(move |i| {
            let middle = (i as f32 + 0.5) * pitch;
            let left = if i == 0 { 0.0 } else { middle - pitch / 4.0 };
            let right = if i == TEETH - 1 {
                width
            } else {
                middle + pitch / 4.0
            };
            let y = self.0[i] * step;
            [(left, y), (right, y)]
        })
    }
}

/// The large pair in the detail view. `closed` runs from 0, two different keys, to 1,
/// the Linux key cut like the Windows key and pushed against it.
pub fn pair(windows: Teeth, linux: Teeth, closed: f32, colors: Palette) -> impl IntoElement {
    let linux_top = LINUX_CLOSED + windows.gap(linux) * DEPTH * (1.0 - closed);
    div()
        .relative()
        .w_full()
        .h(px(PAIR_HEIGHT))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let linux = linux.towards(windows, closed);
                    paint_windows(bounds, windows, colors, window);
                    paint_linux(bounds, linux, linux_top, colors, window);
                },
            )
            .size_full(),
        )
        .child(
            label("Windows", colors.on_windows)
                .left(px(BLADE_X + 31.0))
                .top(px(40.0)),
        )
        .child(
            label("Linux", colors.on_linux)
                .right(px(BLADE_X + 31.0))
                .top(px(linux_top + 60.0)),
        )
}

const PAIR_HEIGHT: f32 = 244.0;
const BOW: f32 = 96.0;
const BLADE_X: f32 = 73.0;
const BLADE_HEIGHT: f32 = 100.0;
const WINDOWS_TOP: f32 = 20.0;
const LINUX_CLOSED: f32 = 80.0;
const DEPTH: f32 = 11.0;

fn label(text: &'static str, color: Hsla) -> gpui::Div {
    div()
        .absolute()
        .text_size(px(14.0))
        .line_height(px(20.0))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(color)
        .child(text)
}

fn paint_windows(bounds: Bounds<Pixels>, teeth: Teeth, colors: Palette, window: &mut Window) {
    let origin = bounds.origin;
    let width = f32::from(bounds.size.width) - 2.0 * BLADE_X;
    let root = BLADE_HEIGHT - 4.0 * DEPTH;
    let mut corners = vec![(0.0, 0.0, 0.0), (width, 0.0, 16.0)];
    corners.extend(
        teeth
            .edge(width, DEPTH)
            .rev()
            .map(|(x, y)| (x, root + y, 5.0)),
    );
    paint_shape(
        &corners,
        origin + offset(BLADE_X, WINDOWS_TOP),
        colors.windows,
        window,
    );
    paint_rect(origin, (0.0, 0.0), (BOW, BOW), 28.8, colors.windows, window);
    paint_rect(
        origin,
        (19.2, 35.5),
        (25.0, 25.0),
        7.0,
        colors.panel,
        window,
    );
    let groove = colors.on_windows.opacity(0.28);
    paint_rect(
        origin,
        (BLADE_X + 16.0, 30.0),
        (width - 32.0, 2.0),
        1.0,
        groove,
        window,
    );
}

fn paint_linux(
    bounds: Bounds<Pixels>,
    teeth: Teeth,
    top: f32,
    colors: Palette,
    window: &mut Window,
) {
    let origin = bounds.origin;
    let full = f32::from(bounds.size.width);
    let width = full - 2.0 * BLADE_X;
    let mut corners: Vec<_> = teeth.edge(width, DEPTH).map(|(x, y)| (x, y, 5.0)).collect();
    corners.extend([(width, BLADE_HEIGHT, 0.0), (0.0, BLADE_HEIGHT, 16.0)]);
    paint_shape(
        &corners,
        origin + offset(BLADE_X, top),
        colors.linux,
        window,
    );

    let bow = origin + offset(full - BOW, top + 24.0);
    let petals: Vec<_> = (0..96)
        .map(|i| {
            let angle = i as f32 / 96.0 * std::f32::consts::TAU;
            let radius = BOW / 2.0 * (0.95 + 0.05 * (8.0 * angle).cos());
            (
                BOW / 2.0 + radius * angle.cos(),
                BOW / 2.0 + radius * angle.sin(),
                0.0,
            )
        })
        .collect();
    paint_shape(&petals, bow, colors.linux, window);
    paint_rect(bow, (51.8, 35.5), (25.0, 25.0), 12.5, colors.panel, window);
    let groove = colors.on_linux.opacity(0.28);
    paint_rect(
        origin,
        (BLADE_X + 16.0, top + 88.0),
        (width - 32.0, 2.0),
        1.0,
        groove,
        window,
    );
}

/// The small pattern in a list row. A missing key is an outline.
pub fn badge(
    windows: Option<Teeth>,
    linux: Option<Teeth>,
    windows_color: Hsla,
    linux_color: Hsla,
    outline: Hsla,
) -> impl IntoElement {
    const WIDTH: f32 = 44.0;
    const STEP: f32 = 2.25;
    let linux_top = match (windows, linux) {
        (Some(windows), Some(linux)) => 6.0 + windows.gap(linux) * STEP,
        _ => 7.0,
    };
    let height = if linux.is_some() {
        linux_top + 14.0
    } else {
        21.0
    };
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let origin = bounds.origin;
            if let Some(windows) = windows {
                let mut corners = vec![(0.0, 0.0, 0.0), (WIDTH, 0.0, 1.4)];
                corners.extend(
                    windows
                        .edge(WIDTH, STEP)
                        .rev()
                        .map(|(x, y)| (x, 5.0 + y, 1.2)),
                );
                paint_shape(&corners, origin, windows_color, window);
            } else {
                paint_missing(origin, (WIDTH, 5.0), outline, window);
            }
            if let Some(linux) = linux {
                let mut corners: Vec<_> =
                    linux.edge(WIDTH, STEP).map(|(x, y)| (x, y, 1.2)).collect();
                corners.extend([(WIDTH, 14.0, 0.0), (0.0, 14.0, 1.4)]);
                paint_shape(
                    &corners,
                    origin + offset(0.0, linux_top),
                    linux_color,
                    window,
                );
            } else {
                paint_missing(origin + offset(0.0, 16.0), (WIDTH, 5.0), outline, window);
            }
        },
    )
    .w(px(WIDTH))
    .h(px(height))
}

fn paint_missing(
    origin: Point<Pixels>,
    (width, height): (f32, f32),
    color: Hsla,
    window: &mut Window,
) {
    window.paint_quad(quad(
        Bounds::new(origin, size(px(width), px(height))),
        px(2.0),
        transparent_black(),
        px(1.0),
        color,
        gpui::BorderStyle::Dashed,
    ));
}

fn paint_rect(
    origin: Point<Pixels>,
    (x, y): (f32, f32),
    (width, height): (f32, f32),
    radius: f32,
    color: Hsla,
    window: &mut Window,
) {
    window.paint_quad(quad(
        Bounds::new(origin + offset(x, y), size(px(width), px(height))),
        px(radius),
        color,
        px(0.0),
        transparent_black(),
        Default::default(),
    ));
}

/// Fills a closed shape. Each corner is `(x, y, how far the rounding starts before it)`.
fn paint_shape(
    corners: &[(f32, f32, f32)],
    origin: Point<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    let mut path = PathBuilder::fill();
    for (i, &(x, y, round)) in corners.iter().enumerate() {
        let towards = |(to_x, to_y, _): (f32, f32, f32)| {
            let (dx, dy) = (to_x - x, to_y - y);
            let length = dx.hypot(dy);
            let part = if length > 0.0 {
                (round / length).min(0.5)
            } else {
                0.0
            };
            origin + offset(x + dx * part, y + dy * part)
        };
        let start = towards(corners[(i + corners.len() - 1) % corners.len()]);
        let end = towards(corners[(i + 1) % corners.len()]);
        if i == 0 {
            path.move_to(start);
        } else {
            path.line_to(start);
        }
        if start != end {
            path.curve_to(end, origin + offset(x, y));
        }
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn offset(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teeth_stay_in_range_and_never_repeat_in_a_row() {
        for seed in 0..500 {
            let teeth = Teeth::from_seed(seed).0;
            assert!(teeth.iter().all(|depth| (0.0..=4.0).contains(depth)));
            assert!(teeth.windows(2).all(|pair| pair[0] != pair[1]));
        }
    }

    #[test]
    fn a_closed_pair_has_the_same_teeth() {
        let (a, b) = (Teeth::from_seed(1), Teeth::from_seed(2));
        assert_ne!(a, b);
        assert_eq!(b.towards(a, 1.0), a);
    }

    #[test]
    fn the_gap_keeps_every_tooth_clear() {
        let (windows, linux) = (Teeth::from_seed(4), Teeth::from_seed(5));
        let gap = windows.gap(linux);
        assert!(windows.0.iter().zip(linux.0).all(|(w, l)| l + gap >= *w));
        assert_eq!(windows.gap(windows), 0.0);
    }

    #[test]
    fn the_edge_runs_from_side_to_side() {
        let edge: Vec<_> = Teeth::from_seed(3).edge(110.0, 1.0).collect();
        assert_eq!(edge.first().unwrap().0, 0.0);
        assert_eq!(edge.last().unwrap().0, 110.0);
        assert!(edge.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}
