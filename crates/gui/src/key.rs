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
    /// The same words always give the same teeth.
    pub fn from_words(words: &str) -> Self {
        // FNV-1a
        Self::from_seed(words.bytes().fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
        }))
    }

    fn from_seed(mut seed: u64) -> Self {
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

/// The large pair in the detail view. A missing key is an outline.
#[derive(Clone, Copy)]
pub struct Pair {
    pub windows: Option<Teeth>,
    pub linux: Option<Teeth>,
    /// The Linux key is steel, like the Windows key, while it can't be used or synced.
    pub linux_ready: bool,
    pub no_windows: &'static str,
    pub no_linux: &'static str,
    /// 1 in a wide window, less in a narrow one.
    pub scale: f32,
}

impl Pair {
    /// `closed` runs from 0, two different keys, to 1, the Linux key cut like the Windows
    /// key and pushed against it.
    pub fn draw(self, closed: f32, colors: Palette) -> impl IntoElement {
        let s = self.scale;
        let linux_top = match (self.windows, self.linux) {
            (Some(windows), Some(linux)) => {
                LINUX_CLOSED + windows.gap(linux) * DEPTH * (1.0 - closed)
            }
            (None, _) => LINUX_CLOSED,
            (_, None) => MISSING_LINUX,
        };
        let (linux_color, on_linux) = if self.linux_ready {
            (colors.linux, colors.on_linux)
        } else {
            (colors.windows, colors.on_windows)
        };
        let windows_label = match self.windows {
            Some(_) => label("Windows", colors.on_windows).top(px(39.0 * s)),
            None => label(self.no_windows, colors.text).top(px(48.0 * s - 10.0)),
        };
        let linux_label = match self.linux {
            Some(_) => label("Linux", on_linux).top(px((linux_top + 73.0) * s - 13.0)),
            None => label(self.no_linux, colors.text).top(px((linux_top + 48.0) * s - 10.0)),
        };
        div()
            .relative()
            .w_full()
            .h(px(PAIR_HEIGHT * s))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let mut pen = Pen {
                            origin: bounds.origin,
                            scale: s,
                            window,
                        };
                        let width = f32::from(bounds.size.width) / s;
                        match self.windows {
                            Some(windows) => paint_windows(&mut pen, width, windows, colors),
                            None => {
                                pen.dashes((0.0, 0.0), (BOW, BOW), 28.8, colors.outline);
                                pen.dashes(
                                    (BOW, WINDOWS_TOP),
                                    (width - BLADE_X - BOW, MISSING_BLADE),
                                    8.0,
                                    colors.outline,
                                );
                            }
                        }
                        match self.linux {
                            Some(linux) => {
                                let linux =
                                    self.windows.map_or(linux, |w| linux.towards(w, closed));
                                let color = (linux_color, on_linux);
                                paint_linux(&mut pen, width, linux, linux_top, color, colors);
                            }
                            None => {
                                pen.dashes(
                                    (BLADE_X, linux_top + 20.0),
                                    (width - BLADE_X - BOW, MISSING_BLADE),
                                    8.0,
                                    colors.outline,
                                );
                                pen.dashes(
                                    (width - BOW, linux_top),
                                    (BOW, BOW),
                                    BOW / 2.0,
                                    colors.outline,
                                );
                            }
                        }
                    },
                )
                .size_full(),
            )
            .child(windows_label.left(px((BLADE_X + 31.0) * s)))
            .child(linux_label.right(px((BLADE_X + 31.0) * s)))
    }
}

const PAIR_HEIGHT: f32 = 244.0;
const BOW: f32 = 96.0;
const BLADE_X: f32 = 73.0;
const BLADE_HEIGHT: f32 = 100.0;
const WINDOWS_TOP: f32 = 20.0;
const LINUX_CLOSED: f32 = 80.0;
const MISSING_LINUX: f32 = 128.0;
const MISSING_BLADE: f32 = 56.0;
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

fn paint_windows(pen: &mut Pen, full: f32, teeth: Teeth, colors: Palette) {
    let width = full - 2.0 * BLADE_X;
    let root = BLADE_HEIGHT - 4.0 * DEPTH;
    let mut corners = vec![(0.0, 0.0, 0.0), (width, 0.0, 16.0)];
    corners.extend(
        teeth
            .edge(width, DEPTH)
            .rev()
            .map(|(x, y)| (x, root + y, 5.0)),
    );
    pen.shape(&corners, (BLADE_X, WINDOWS_TOP), colors.windows);
    pen.rect((0.0, 0.0), (BOW, BOW), 28.8, colors.windows);
    pen.rect((19.2, 35.5), (25.0, 25.0), 7.0, colors.panel);
    let groove = colors.on_windows.opacity(0.28);
    pen.rect((BLADE_X + 16.0, 30.0), (width - 32.0, 2.0), 1.0, groove);
}

fn paint_linux(
    pen: &mut Pen,
    full: f32,
    teeth: Teeth,
    top: f32,
    (color, on_color): (Hsla, Hsla),
    colors: Palette,
) {
    let width = full - 2.0 * BLADE_X;
    let mut corners: Vec<_> = teeth.edge(width, DEPTH).map(|(x, y)| (x, y, 5.0)).collect();
    corners.extend([(width, BLADE_HEIGHT, 0.0), (0.0, BLADE_HEIGHT, 16.0)]);
    pen.shape(&corners, (BLADE_X, top), color);

    let (bow_x, bow_y) = (full - BOW, top + 24.0);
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
    pen.shape(&petals, (bow_x, bow_y), color);
    pen.rect(
        (bow_x + 51.8, bow_y + 35.5),
        (25.0, 25.0),
        12.5,
        colors.panel,
    );
    let groove = on_color.opacity(0.28);
    pen.rect(
        (BLADE_X + 16.0, top + 88.0),
        (width - 32.0, 2.0),
        1.0,
        groove,
    );
}

/// The cut edge of one old key, for a row in the backups.
pub fn strip(teeth: Teeth, color: Hsla) -> impl IntoElement {
    const WIDTH: f32 = 110.0;
    const HEIGHT: f32 = 26.0;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let mut pen = Pen {
                origin: bounds.origin,
                scale: 1.0,
                window,
            };
            let mut corners: Vec<_> = teeth.edge(WIDTH, 3.0).map(|(x, y)| (x, y, 2.0)).collect();
            corners.extend([(WIDTH, HEIGHT, 3.0), (0.0, HEIGHT, 3.0)]);
            pen.shape(&corners, (0.0, 0.0), color);
        },
    )
    .flex_none()
    .w(px(WIDTH))
    .h(px(HEIGHT))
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
            let mut pen = Pen {
                origin: bounds.origin,
                scale: 1.0,
                window,
            };
            if let Some(windows) = windows {
                let mut corners = vec![(0.0, 0.0, 0.0), (WIDTH, 0.0, 1.4)];
                corners.extend(
                    windows
                        .edge(WIDTH, STEP)
                        .rev()
                        .map(|(x, y)| (x, 5.0 + y, 1.2)),
                );
                pen.shape(&corners, (0.0, 0.0), windows_color);
            } else {
                pen.dashes((0.0, 0.0), (WIDTH, 5.0), 2.0, outline);
            }
            if let Some(linux) = linux {
                let mut corners: Vec<_> =
                    linux.edge(WIDTH, STEP).map(|(x, y)| (x, y, 1.2)).collect();
                corners.extend([(WIDTH, 14.0, 0.0), (0.0, 14.0, 1.4)]);
                pen.shape(&corners, (0.0, linux_top), linux_color);
            } else {
                pen.dashes((0.0, 16.0), (WIDTH, 5.0), 2.0, outline);
            }
        },
    )
    .flex_none()
    .w(px(WIDTH))
    .h(px(height))
}

/// Paints in the measurements of the design, moved and scaled to where they belong.
struct Pen<'a> {
    origin: Point<Pixels>,
    scale: f32,
    window: &'a mut Window,
}

impl Pen<'_> {
    fn at(&self, (x, y): (f32, f32)) -> Point<Pixels> {
        self.origin + point(px(x * self.scale), px(y * self.scale))
    }

    fn area(&self, at: (f32, f32), (width, height): (f32, f32)) -> Bounds<Pixels> {
        Bounds::new(
            self.at(at),
            size(px(width * self.scale), px(height * self.scale)),
        )
    }

    fn rect(&mut self, at: (f32, f32), size: (f32, f32), radius: f32, color: Hsla) {
        self.window.paint_quad(quad(
            self.area(at, size),
            px(radius * self.scale),
            color,
            px(0.0),
            transparent_black(),
            Default::default(),
        ));
    }

    fn dashes(&mut self, at: (f32, f32), size: (f32, f32), radius: f32, color: Hsla) {
        self.window.paint_quad(quad(
            self.area(at, size),
            px(radius * self.scale),
            transparent_black(),
            px(1.0),
            color,
            gpui::BorderStyle::Dashed,
        ));
    }

    /// Fills a closed shape. Each corner is `(x, y, how far the rounding starts before it)`.
    fn shape(&mut self, corners: &[(f32, f32, f32)], (left, top): (f32, f32), color: Hsla) {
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
                self.at((left + x + dx * part, top + y + dy * part))
            };
            let start = towards(corners[(i + corners.len() - 1) % corners.len()]);
            let end = towards(corners[(i + 1) % corners.len()]);
            if i == 0 {
                path.move_to(start);
            } else {
                path.line_to(start);
            }
            if start != end {
                path.curve_to(end, self.at((left + x, top + y)));
            }
        }
        path.close();
        if let Ok(path) = path.build() {
            self.window.paint_path(path, color);
        }
    }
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
