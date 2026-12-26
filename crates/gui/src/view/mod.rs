//! Draws the app: the bar with the pages, and the parts every page uses.

mod backups;
mod devices;
mod dialogs;
mod guide;
mod settings;

use crate::app::{App, Back, Job, Next, Note, Page, PageDown, PageUp, Previous, Rescan};
use crate::helper::Kind;
use crate::text::fill;
use crate::theme::{FONT, Palette};
use gpui::{
    AnyElement, Context, Div, FontFeatures, FontWeight, Hsla, IntoElement, Pixels, Render, Role,
    SharedString, Stateful, Window, div, prelude::*, px,
};
use gpui_material::{Button, ButtonShape, ControlSize, Icon, IconButton, material_theme};
use std::sync::Arc;

macro_rules! icon {
    ($name:literal) => {
        include_bytes!(concat!("../../icons/", $name, ".svg")).as_slice()
    };
}
use icon;

/// Below this width the list and the device don't fit next to each other.
const NARROW: f32 = 760.0;
/// Text and keys stop growing here, so a large screen doesn't pull them apart.
const WIDEST: f32 = 1200.0;

/// What every part of a page needs to draw itself.
#[derive(Clone, Copy)]
struct Look {
    colors: Palette,
    narrow: bool,
    /// Of the whole window.
    width: f32,
}

fn text(size: f32, line: f32, color: Hsla) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(line))
        .text_color(color)
}

fn strong(size: f32, line: f32, color: Hsla) -> Div {
    text(size, line, color).font_weight(FontWeight::MEDIUM)
}

fn picture(data: &'static [u8], size: f32, color: Hsla) -> Icon {
    Icon::svg_data(data).size(px(size)).color_override(color)
}

/// The corners of one row in a group: round at the ends of the group, almost square inside.
fn row_corners(row: Div, first: bool, last: bool) -> Div {
    let corner = |outer: bool| px(if outer { 16.0 } else { 4.0 });
    row.rounded_t(corner(first)).rounded_b(corner(last))
}

fn heading(look: Look, title: impl Into<SharedString>) -> Div {
    let (size, line) = if look.narrow {
        (26.0, 32.0)
    } else {
        (40.0, 48.0)
    };
    strong(size, line, look.colors.text).child(title.into())
}

fn paragraph(look: Look, words: impl Into<SharedString>) -> Div {
    text(16.0, 24.0, look.colors.text_soft)
        .max_w(px(720.0))
        .child(words.into())
}

/// The large panel of a page without a list. A narrow window has no room for its edges.
fn panel(look: Look) -> Div {
    let panel = div().flex().flex_col().w_full();
    if look.narrow {
        panel.px(px(16.0)).pt(px(8.0)).pb(px(24.0))
    } else {
        panel
            .px(px(48.0))
            .py(px(40.0))
            .rounded(px(28.0))
            .bg(look.colors.panel)
    }
}

/// A row on its own surface: high on the panel, or the panel colour when there is no panel.
fn row_color(look: Look) -> Hsla {
    if look.narrow {
        look.colors.panel
    } else {
        look.colors.row
    }
}

impl App {
    /// Turns an action of the app into what a button calls.
    fn call<F>(
        cx: &Context<Self>,
        action: F,
    ) -> impl Fn(&mut Window, &mut gpui::App) + 'static + use<F>
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let this = cx.entity();
        move |window, cx| this.update(cx, |this, cx| action(this, window, cx))
    }

    /// The one action a page is about. Fully round, unlike every other button.
    fn main_button(
        &self,
        id: &'static str,
        label: &'static str,
        icon: &'static [u8],
        job: Job,
        look: Look,
        cx: &Context<Self>,
    ) -> Button {
        Button::filled(id, label)
            .size(ControlSize::Medium)
            .leading_icon(Icon::svg_data(icon))
            .full_width(look.narrow)
            .disabled(self.busy.is_some())
            .on_activate(Self::call(cx, move |this, _, cx| {
                this.start(job.clone(), cx)
            }))
    }

    fn second_button(id: impl Into<gpui::ElementId>, label: &'static str) -> Button {
        Button::tonal(id, label)
            .shape(ButtonShape::Square)
            .height(px(44.0))
    }

    fn order_link(&self, cx: &mut Context<Self>) -> Button {
        Button::text("order", self.text().show_order)
            .shape(ButtonShape::Square)
            .on_activate(Self::call(cx, |this, _, cx| this.open_order(cx)))
    }

    /// Main and other actions: next to each other, or below each other when narrow.
    fn actions(look: Look) -> Div {
        let row = div().flex().gap(px(16.0));
        if look.narrow {
            row.flex_col().items_start().gap(px(12.0))
        } else {
            row.flex_wrap().items_center()
        }
    }

    fn notice(
        look: Look,
        icon: &'static [u8],
        color: Hsla,
        title: &'static str,
        body: impl Into<SharedString>,
    ) -> Div {
        div()
            .flex()
            .gap(px(16.0))
            .p(px(20.0))
            .rounded(px(16.0))
            .bg(look.colors.mark)
            .child(div().flex_none().child(picture(icon, 24.0, color)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(strong(16.0, 24.0, color).child(title))
                    .child(
                        text(14.0, 20.0, look.colors.text_soft)
                            .pt(px(2.0))
                            .child(body.into()),
                    ),
            )
    }

    /// What went wrong, and what the system said about it.
    fn failure(&self, look: Look) -> Option<Div> {
        let t = self.text();
        let Some(Note::Failed(job, trouble)) = &self.note else {
            return None;
        };
        let (title, body) = match (trouble.kind, job) {
            (Kind::Denied, _) => (t.denied_title, t.denied_body.to_owned()),
            (_, Job::Startup(_)) => (t.startup_failed, String::new()),
            (Kind::RolledBack, _) => (t.write_failed, t.rolled_back.to_owned()),
            (Kind::Service, _) => (t.service_failed, t.service_body.to_owned()),
            (_, Job::Scan) => (t.scan_failed, String::new()),
            _ => (t.other_failed, String::new()),
        };
        let said = trouble.detail.trim();
        let body = match said.is_empty() {
            true => body,
            false => format!("{body} {} {said}", t.system_said),
        };
        Some(Self::notice(
            look,
            icon!("error"),
            look.colors.error,
            title,
            body.trim().to_owned(),
        ))
    }

    /// The last job on a page that isn't about one device: how it ended, if there is
    /// something to say.
    fn outcome(&self, look: Look, cx: &mut Context<Self>) -> Option<Div> {
        let t = self.text();
        let words = match &self.note {
            Some(Note::Cancelled) => t.cancelled.to_owned(),
            Some(Note::Restored(name)) => fill(t.restored, "name", name),
            _ => {
                let failure = self.failure(look)?;
                let actions = self.failure_actions(look, cx);
                return Some(
                    div()
                        .pt(px(24.0))
                        .child(failure)
                        .children(actions.map(|row| row.pt(px(20.0)))),
                );
            }
        };
        Some(
            div().pt(px(16.0)).child(
                strong(16.0, 24.0, look.colors.text)
                    .id("said")
                    .role(Role::Status)
                    .child(words),
            ),
        )
    }

    fn failure_actions(&self, look: Look, cx: &mut Context<Self>) -> Option<Div> {
        let t = self.text();
        let Some(Note::Failed(job, _)) = &self.note else {
            return None;
        };
        let copy = if self.copied {
            t.copied
        } else {
            t.copy_details
        };
        Some(
            Self::actions(look)
                .child(self.main_button(
                    "again",
                    t.try_again,
                    icon!("refresh"),
                    job.clone(),
                    look,
                    cx,
                ))
                .child(
                    Button::text("copy", copy)
                        .shape(ButtonShape::Square)
                        .on_activate(Self::call(cx, |this, _, cx| this.copy_details(cx))),
                ),
        )
    }

    fn page_name(&self, page: Page) -> &'static str {
        let t = self.text();
        match page {
            Page::Devices => t.devices,
            Page::Backups => t.backups,
            Page::Settings => t.settings,
        }
    }

    fn page_tab(&self, page: Page, look: Look, cx: &mut Context<Self>) -> Stateful<Div> {
        let colors = look.colors;
        let selected = self.page == page;
        let color = if selected {
            colors.on_selected
        } else {
            colors.text
        };
        let name = self.page_name(page);
        let tab = div()
            .id(name)
            .debug_selector(|| format!("page {page:?}"))
            .role(Role::Tab)
            .aria_label(name)
            .aria_selected(selected)
            .focusable()
            .tab_index(0)
            .cursor_pointer()
            .border_3()
            .rounded(px(12.0))
            .focus_visible(|style| style.border_color(colors.linux))
            .on_click(cx.listener(move |this, _, _, cx| this.open_page(page, cx)));
        if !look.narrow {
            return tab
                .flex()
                .items_center()
                .h(px(44.0))
                .px(px(13.0))
                .when(selected, |tab| tab.bg(colors.selected))
                .when(!selected, |tab| {
                    tab.hover(|style| style.bg(colors.panel_hover))
                })
                .child(strong(14.0, 20.0, color).child(name));
        }
        let icon = match page {
            Page::Devices => icon!("devices"),
            Page::Backups => icon!("history"),
            Page::Settings => icon!("settings"),
        };
        tab.flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(64.0))
                    .h(px(32.0))
                    .rounded(px(16.0))
                    .when(selected, |mark| mark.bg(colors.selected))
                    .child(picture(icon, 24.0, color)),
            )
            .child(strong(13.0, 16.0, colors.text).child(name))
    }

    fn windows_label(&self, look: Look) -> Option<Div> {
        let t = self.text();
        self.answer.as_ref()?;
        let words = match self.windows() {
            Some(windows) => fill(t.windows_on, "disk", &windows.name()),
            None => t.windows_missing.to_owned(),
        };
        Some(
            text(14.0, 20.0, look.colors.text_soft)
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(picture(icon!("hard_drive"), 18.0, look.colors.text_soft))
                .child(words),
        )
    }

    fn refresh_button(&self, cx: &mut Context<Self>) -> Option<IconButton> {
        self.answer.as_ref()?;
        Some(
            IconButton::standard(
                "refresh",
                self.text().scan_again,
                Icon::svg_data(icon!("refresh")),
            )
            .loading(self.busy == Some(Job::Scan))
            .disabled(self.busy.is_some())
            .on_activate(Self::call(cx, |this, _, cx| this.start(Job::Scan, cx))),
        )
    }

    fn top_bar(&self, look: Look, cx: &mut Context<Self>) -> Div {
        let wordmark = text(20.0, 24.0, look.colors.text)
            .font_weight(FontWeight::SEMIBOLD)
            .child("BluezDualPair");
        if !look.narrow {
            let tabs = [Page::Devices, Page::Backups, Page::Settings]
                .map(|page| self.page_tab(page, look, cx));
            return div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(72.0))
                .child(wordmark.pr(px(20.0)))
                .child(
                    div()
                        .id("pages")
                        .role(Role::TabList)
                        .flex()
                        .gap(px(4.0))
                        .children(tabs),
                )
                .child(div().flex_1())
                .when(self.page == Page::Devices, |bar| {
                    bar.gap(px(4.0))
                        .children(self.windows_label(look))
                        .children(self.refresh_button(cx))
                });
        }
        let bar = div().flex().flex_none().flex_col().px(px(16.0));
        if self.page != Page::Devices {
            return bar.pt(px(12.0));
        }
        if self.device_open || self.order_open {
            return bar.child(
                div()
                    .flex()
                    .items_center()
                    .h(px(64.0))
                    .child(
                        div().ml(px(-12.0)).child(
                            IconButton::standard(
                                "back",
                                self.text().back,
                                Icon::svg_data(icon!("arrow_back")),
                            )
                            .on_activate(Self::call(cx, |this, _, cx| this.back(cx))),
                        ),
                    )
                    .child(strong(16.0, 24.0, look.colors.text).child(self.text().devices)),
            );
        }
        bar.pb(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(64.0))
                    .child(wordmark)
                    .children(self.refresh_button(cx)),
            )
            .children(self.windows_label(look))
    }

    fn page_body(&self, look: Look, cx: &mut Context<Self>) -> AnyElement {
        match self.page {
            Page::Settings => return self.settings_page(look, cx).into_any_element(),
            _ if self.answer.is_none() => return self.before_scan(look, cx).into_any_element(),
            Page::Backups => return self.backups_page(look, cx).into_any_element(),
            Page::Devices => {}
        }
        if self.windows().is_none() {
            self.windows_missing(look, cx).into_any_element()
        } else if self.order_open || self.devices().next().is_none() {
            self.pairing_order(look, cx).into_any_element()
        } else {
            self.devices_page(look, cx).into_any_element()
        }
    }

    /// A page that scrolls as a whole.
    fn scrolling(&self, page: impl IntoElement) -> Stateful<Div> {
        div()
            .id("page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(page)
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width);
        let look = Look {
            colors: Palette::new(material_theme(cx)),
            narrow: width < NARROW,
            width,
        };
        let edge: Pixels = px(if look.narrow { 0.0 } else { 24.0 });
        div()
            .id("app")
            .key_context("BluezDualPair")
            .track_focus(&self.focus)
            .on_action(|_: &Next, window, cx| window.focus_next(cx))
            .on_action(|_: &Previous, window, cx| window.focus_prev(cx))
            .on_action(cx.listener(|this, _: &Back, _, cx| this.back(cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.scroll_page(-1.0, cx)))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.scroll_page(1.0, cx)))
            .on_action(cx.listener(|this, _: &Rescan, _, cx| this.start(Job::Scan, cx)))
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .bg(look.colors.surface)
            .font_family(FONT)
            .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .max_w(px(WIDEST))
                    .px(edge)
                    .child(self.top_bar(look, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .pt(px(if look.narrow { 0.0 } else { 8.0 }))
                            .pb(edge)
                            .child(self.page_body(look, cx)),
                    ),
            )
            .when(look.narrow, |app| {
                let tabs = [Page::Devices, Page::Backups, Page::Settings]
                    .map(|page| self.page_tab(page, look, cx));
                app.child(
                    div()
                        .id("pages")
                        .role(Role::TabList)
                        .flex()
                        .flex_none()
                        .w_full()
                        .h(px(80.0))
                        .p(px(4.0))
                        .bg(look.colors.panel)
                        .children(tabs),
                )
            })
            .children(self.dialog(look, cx))
    }
}
