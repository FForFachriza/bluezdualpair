//! The questions that need an answer first.

use super::{Look, icon, picture, row_corners, strong, text};
use crate::app::{App, Ask, Job};
use crate::text::fill;
use gpui::{Context, Div, Role, SharedString, Stateful, div, prelude::*, px};
use gpui_material::{Dialog, SemanticTone};

impl App {
    pub(super) fn dialog(&self, look: Look, cx: &Context<Self>) -> Option<Dialog> {
        let t = self.text();
        Some(match self.ask.clone()? {
            Ask::Delete {
                id,
                target,
                name,
                time,
            } => Dialog::new("delete", &self.dialog, t.delete_title)
                .description(fill(&fill(t.delete_body, "time", &time), "name", &name))
                .on_confirm(
                    t.delete,
                    Self::call(cx, move |this, _, cx| {
                        this.start(Job::Delete(id.clone(), target), cx)
                    }),
                )
                .confirm_tone(SemanticTone::Danger)
                .cancel_label(t.cancel),
            Ask::Limit => {
                let choices = [5, 10, 20, 0].map(|count| {
                    let label = match count {
                        0 => t.limit_choice_all.to_owned(),
                        count => fill(t.limit_choice, "count", &count.to_string()),
                    };
                    let chosen = self.settings.keep == count;
                    (
                        choice(label.into(), None, chosen, look),
                        Self::call(cx, move |this, _, cx| this.set_limit(count, cx)),
                    )
                });
                self.choices(t.limit_title, choices.into())
                    .description(t.limit_body)
            }
            Ask::Partition => {
                let current = self.windows().map(|windows| windows.name());
                let windows = self.answer.iter().flat_map(|a| &a.report.windows);
                let choices = windows
                    .map(|windows| {
                        let name = windows.name();
                        let devices = windows
                            .adapters
                            .iter()
                            .flat_map(|adapter| &adapter.devices)
                            .filter_map(|device| device.name.clone())
                            .collect::<Vec<_>>()
                            .join(", ");
                        let chosen = current.as_ref() == Some(&name);
                        (
                            choice(name.clone().into(), Some(devices.into()), chosen, look),
                            Self::call(cx, move |this, _, cx| this.set_windows(name.clone(), cx)),
                        )
                    })
                    .collect();
                self.choices(t.partition_title, choices)
            }
        })
    }

    /// A dialog that closes as soon as one of its rows is picked.
    fn choices(
        &self,
        title: &'static str,
        rows: Vec<(
            Stateful<Div>,
            impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
        )>,
    ) -> Dialog {
        let last = rows.len().saturating_sub(1);
        Dialog::new("choose", &self.dialog, title)
            .body_content(move |_, dismiss| {
                div()
                    .id("choices")
                    .role(Role::RadioGroup)
                    .aria_label(title)
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .children(rows.into_iter().enumerate().map(|(place, (row, pick))| {
                        let dismiss = dismiss.clone();
                        let corner = |outer| px(if outer { 16.0 } else { 4.0 });
                        row.rounded_t(corner(place == 0))
                            .rounded_b(corner(place == last))
                            .on_click(move |_, window, cx| {
                                pick(window, cx);
                                dismiss.activate(window, cx);
                            })
                    }))
            })
            .cancel_label(self.text().cancel)
    }
}

fn choice(
    label: SharedString,
    note: Option<SharedString>,
    chosen: bool,
    look: Look,
) -> Stateful<Div> {
    let colors = look.colors;
    let (background, color, soft) = if chosen {
        (colors.selected, colors.on_selected, colors.on_selected)
    } else {
        (colors.mark, colors.text, colors.text_soft)
    };
    row_corners(div(), true, true)
        .id(label.clone())
        .debug_selector(|| format!("choice {label}"))
        .role(Role::RadioButton)
        .aria_label(label.clone())
        .aria_selected(chosen)
        .focusable()
        .tab_index(0)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(12.0))
        .min_h(px(52.0))
        .px(px(13.0))
        .py(px(6.0))
        .bg(background)
        .border_3()
        .border_color(background)
        .focus_visible(|style| style.border_color(colors.linux))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(strong(16.0, 24.0, color).child(label))
                .children(
                    note.filter(|note| !note.is_empty())
                        .map(|note| text(14.0, 20.0, soft).truncate().child(note)),
                ),
        )
        .when(chosen, |row| {
            row.child(picture(icon!("check"), 20.0, color))
        })
}
