//! The old Linux keys, newest first, by day.

use super::devices::kind_icon;
use super::{Look, heading, icon, panel, paragraph, picture, row_color, row_corners, strong, text};
use crate::app::{App, Ask, Job, Note};
use crate::key::{Teeth, strip};
use crate::text::{Text, fill};
use bluezdualpair_core::change::{Action, Saved};
use chrono::{DateTime, Datelike, Local, NaiveDate};
use gpui::{Context, Div, Role, SharedString, Stateful, div, prelude::*, px};
use gpui_material::{Icon, IconButton};

/// One old key of one device.
struct Entry {
    id: String,
    made: DateTime<Local>,
    before: Option<Action>,
    saved: Saved,
}

impl App {
    pub(super) fn backups_page(&self, look: Look, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.text();
        let mut page = panel(look)
            .child(heading(look, t.old_keys))
            .child(paragraph(look, t.old_keys_body).pt(px(8.0)));
        let said = match &self.note {
            Some(Note::Cancelled) => Some(t.cancelled.to_owned()),
            Some(Note::Restored(name)) => Some(fill(t.restored, "name", name)),
            _ => None,
        };
        if let Some(words) = said {
            page = page.child(
                strong(16.0, 24.0, look.colors.text)
                    .id("said")
                    .role(Role::Status)
                    .pt(px(16.0))
                    .child(words),
            );
        }
        if let Some(failure) = self.failure(look) {
            page = page
                .child(div().pt(px(24.0)).child(failure))
                .children(self.failure_actions(look, cx).map(|row| row.pt(px(20.0))));
        }
        let entries = self.entries();
        if entries.is_empty() {
            return self.scrolling(
                page.child(
                    div()
                        .mt(px(24.0))
                        .p(px(24.0))
                        .rounded(px(16.0))
                        .bg(row_color(look))
                        .child(strong(16.0, 24.0, look.colors.text).child(t.no_backups))
                        .child(
                            text(14.0, 20.0, look.colors.text_soft)
                                .pt(px(2.0))
                                .child(t.no_backups_body),
                        ),
                ),
            );
        }
        let today = Local::now().date_naive();
        for day in entries.chunk_by(|a, b| a.made.date_naive() == b.made.date_naive()) {
            let last = day.len() - 1;
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        strong(14.0, 20.0, look.colors.text_soft)
                            .px(px(16.0))
                            .pt(px(24.0))
                            .pb(px(10.0))
                            .child(day_name(day[0].made.date_naive(), today, t)),
                    )
                    .children(day.iter().enumerate().map(|(place, entry)| {
                        self.entry(entry, (place == 0, place == last), look, cx)
                    })),
            );
        }
        let kept = match self.settings.keep {
            0 => t.kept_all.to_owned(),
            count => fill(t.kept, "count", &count.to_string()),
        };
        self.scrolling(
            page.child(
                text(14.0, 20.0, look.colors.text_soft)
                    .px(px(16.0))
                    .pt(px(24.0))
                    .child(kept),
            ),
        )
    }

    fn entries(&self) -> Vec<Entry> {
        let backups = self.answer.iter().flat_map(|answer| &answer.backups);
        let mut entries: Vec<Entry> = backups
            .flat_map(|backup| {
                backup.devices.iter().map(|saved| Entry {
                    id: backup.id.clone(),
                    made: backup.made.with_timezone(&Local),
                    before: backup.before,
                    saved: saved.clone(),
                })
            })
            .collect();
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.made));
        entries
    }

    fn entry(
        &self,
        entry: &Entry,
        (first, last): (bool, bool),
        look: Look,
        cx: &mut Context<Self>,
    ) -> Div {
        let (t, colors) = (self.text(), look.colors);
        let name = self.name(entry.saved.name.as_deref());
        let time = entry.made.format("%H:%M").to_string();
        let made = fill(
            match entry.before {
                Some(Action::Sync) => t.before_sync,
                Some(Action::Restore) => t.before_restore,
                None => t.made_at,
            },
            "time",
            &time,
        );
        let target = entry.saved.target;
        let key = format!("{} {} {}", entry.id, target.adapter, target.device);
        let job = Job::Restore(entry.id.clone(), target);
        let restore = Self::second_button(SharedString::from(format!("restore {key}")), t.restore)
            .loading(self.busy.as_ref() == Some(&job))
            .disabled(self.busy.is_some())
            .on_activate(Self::call(cx, move |this, _, cx| {
                this.start(job.clone(), cx)
            }));
        let ask = Ask::Delete {
            id: entry.id.clone(),
            target,
            name: name.clone(),
            time: entry.made.format("%H:%M").to_string(),
        };
        let delete = IconButton::standard(
            SharedString::from(format!("delete {key}")),
            t.delete,
            Icon::svg_data(icon!("delete")),
        )
        .disabled(self.busy.is_some())
        .on_activate(Self::call(cx, move |this, window, cx| {
            this.open_dialog(ask.clone(), window, cx)
        }));
        let title = div()
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .gap(px(16.0))
            .child(picture(kind_icon(entry.saved.kind), 24.0, colors.text))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(strong(16.0, 24.0, colors.text).truncate().child(name))
                    .child(text(14.0, 20.0, colors.text_soft).truncate().child(made)),
            );
        let teeth = strip(Teeth::from_words(&key), colors.windows);
        let row = row_corners(div(), first, last).bg(row_color(look)).flex();
        if look.narrow {
            return row
                .flex_col()
                .gap(px(8.0))
                .py(px(12.0))
                .pl(px(16.0))
                .pr(px(8.0))
                .child(div().flex().child(title))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .pl(px(40.0))
                        .child(teeth)
                        .child(div().flex_1())
                        .child(restore)
                        .child(delete),
                );
        }
        row.items_center()
            .min_h(px(72.0))
            .pl(px(20.0))
            .pr(px(12.0))
            .gap(px(16.0))
            .child(title)
            .child(teeth)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .child(restore)
                    .child(delete),
            )
    }
}

fn day_name(day: NaiveDate, today: NaiveDate, t: &Text) -> String {
    if day == today {
        t.today.to_owned()
    } else if today.pred_opt() == Some(day) {
        t.yesterday.to_owned()
    } else {
        format!(
            "{} {} {}",
            day.day(),
            t.months[day.month0() as usize],
            day.year()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Language;

    #[test]
    fn days_have_names() {
        let day = |d| NaiveDate::from_ymd_opt(2027, 1, d).unwrap();
        let t = Language::Indonesian.text();
        assert_eq!(day_name(day(2), day(2), t), "Hari ini");
        assert_eq!(day_name(day(1), day(2), t), "Kemarin");
        let christmas = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        assert_eq!(day_name(christmas, day(2), t), "24 Desember 2026");
        // A clock that was wrong when the backup was made.
        assert_eq!(day_name(day(9), day(2), t), "9 Januari 2027");
    }
}
