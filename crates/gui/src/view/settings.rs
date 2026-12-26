//! The few things to choose.

use super::{Look, heading, icon, panel, picture, row_color, row_corners, strong, text};
use crate::app::{App, Ask, Job};
use crate::text::{Language, fill};
use gpui::{Context, Div, IntoElement, Role, SharedString, Stateful, div, prelude::*, px};
use gpui_material::{Icon, LoadingIndicator, Switch};

impl App {
    pub(super) fn settings_page(&self, look: Look, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.text();
        let partition = match (self.windows(), &self.answer) {
            (Some(windows), _) => fill(t.partition_value, "disk", &windows.name()),
            (None, Some(_)) => t.partition_none.to_owned(),
            (None, None) => t.partition_unknown.to_owned(),
        };
        let several = self
            .answer
            .as_ref()
            .is_some_and(|answer| answer.report.windows.len() > 1);
        let change_partition = several.then(|| {
            Self::second_button("partition", t.change_partition)
                .on_activate(Self::call(cx, |this, window, cx| {
                    this.open_dialog(Ask::Partition, window, cx)
                }))
        });
        let limit = match self.settings.keep {
            0 => t.limit_all.to_owned(),
            count => fill(t.limit_value, "count", &count.to_string()),
        };
        let change_limit = Self::second_button("limit", t.change_limit)
            .on_activate(Self::call(cx, |this, window, cx| {
                this.open_dialog(Ask::Limit, window, cx)
            }));
        let startup = self
            .startup()
            .map(|on| (t.startup, self.startup_switch(on, cx)));
        let first = startup.is_none();
        let source = if self.system_colours {
            t.colours_system
        } else {
            t.colours_brass
        };
        let group = || div().flex().flex_col().gap(px(2.0)).mt(px(24.0));
        self.scrolling(
            panel(look)
                .child(heading(look, t.settings))
                .children(self.outcome(look, cx))
                .child(
                    group()
                        .children(startup.map(|(title, switch)| {
                            row(look, (true, false), title, t.startup_body, Some(switch))
                        }))
                        .child(row(
                            look,
                            (first, false),
                            t.partition,
                            partition,
                            change_partition,
                        ))
                        .child(row(look, (false, true), t.limit, limit, Some(change_limit))),
                )
                .child(
                    group()
                        .child(row(
                            look,
                            (true, false),
                            t.language,
                            t.language_body.to_owned(),
                            Some(self.languages(look, cx)),
                        ))
                        .child(row(
                            look,
                            (false, true),
                            t.colours,
                            t.colours_body.to_owned(),
                            Some(text(14.0, 20.0, look.colors.text_soft).child(source)),
                        )),
                ),
        )
    }

    fn startup_switch(&self, on: bool, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        let working = matches!(self.busy, Some(Job::Startup(_)));
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .when(working, |row| {
                row.child(LoadingIndicator::new("working", self.text().startup).size(px(32.0)))
            })
            .child(
                Switch::new("startup", self.text().startup, on)
                    .show_label(false)
                    .checked_icon(Icon::svg_data(icon!("check")))
                    .disabled(self.busy.is_some())
                    .on_change(move |on, _, cx| {
                        this.update(cx, |this, cx| this.start(Job::Startup(on), cx))
                    }),
            )
    }

    fn languages(&self, look: Look, cx: &mut Context<Self>) -> Stateful<Div> {
        let colors = look.colors;
        let current = self.settings.language();
        let choice = |language: Language, name: &'static str, cx: &mut Context<Self>| {
            let chosen = language == current;
            let (background, color) = if chosen {
                (colors.selected, colors.on_selected)
            } else {
                (colors.mark, colors.text)
            };
            div()
                .id(name)
                .debug_selector(|| format!("language {name}"))
                .role(Role::RadioButton)
                .aria_label(name)
                .aria_selected(chosen)
                .focusable()
                .tab_index(0)
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(px(44.0))
                .px(px(13.0))
                .border_3()
                .border_color(background)
                .rounded(px(if chosen { 12.0 } else { 4.0 }))
                .bg(background)
                .focus_visible(|style| style.border_color(colors.linux))
                .on_click(cx.listener(move |this, _, _, cx| this.set_language(language, cx)))
                .when(chosen, |choice| {
                    choice.child(picture(icon!("check"), 18.0, color))
                })
                .child(strong(14.0, 20.0, color).child(name))
        };
        let english = choice(Language::English, "English", cx);
        let indonesian = choice(Language::Indonesian, "Indonesia", cx);
        div()
            .id("languages")
            .role(Role::RadioGroup)
            .aria_label(self.text().language)
            .flex()
            .gap(px(2.0))
            .child(english)
            .child(indonesian)
    }
}

fn row(
    look: Look,
    (first, last): (bool, bool),
    title: &'static str,
    body: impl Into<SharedString>,
    control: Option<impl IntoElement>,
) -> Div {
    let words = div()
        .min_w_0()
        .child(strong(16.0, 24.0, look.colors.text).child(title))
        .child(
            text(14.0, 20.0, look.colors.text_soft)
                .max_w(px(600.0))
                .child(body.into()),
        );
    let row = row_corners(div(), first, last)
        .flex()
        .gap(px(12.0))
        .bg(row_color(look));
    if look.narrow {
        row.flex_col()
            .items_start()
            .p(px(16.0))
            .child(words)
            .children(control)
    } else {
        row.items_center()
            .min_h(px(80.0))
            .px(px(24.0))
            .py(px(12.0))
            .child(words.flex_1())
            .children(control.map(|control| div().flex_none().child(control)))
    }
}
