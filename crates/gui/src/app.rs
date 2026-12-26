//! What the app knows and what it does. The files in `view` draw it.

use crate::helper::{Helper, Kind, Trouble};
use crate::key::Teeth;
use crate::settings::Settings;
use crate::text::{Language, Text};
use crate::theme;
use bluezdualpair_core::change::Target;
use bluezdualpair_core::reply::Answer;
use bluezdualpair_core::scan::{Device, Status, Windows};
use gpui::{
    AppContext, ClipboardItem, Context, Entity, FocusHandle, KeyBinding, ScrollHandle,
    SharedString, Window, actions, point, px,
};
use gpui_material::theme::Appearance;
use gpui_material::{DialogState, material_theme, set_material_theme};

actions!(
    bluezdualpair,
    [Next, Previous, Back, Rescan, PageUp, PageDown]
);

pub fn keys() -> [KeyBinding; 7] {
    [
        KeyBinding::new("tab", Next, None),
        KeyBinding::new("shift-tab", Previous, None),
        KeyBinding::new("escape", Back, Some("BluezDualPair")),
        KeyBinding::new("ctrl-r", Rescan, Some("BluezDualPair")),
        KeyBinding::new("pageup", PageUp, Some("BluezDualPair")),
        KeyBinding::new("pagedown", PageDown, Some("BluezDualPair")),
        KeyBinding::new("f5", Rescan, Some("BluezDualPair")),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Devices,
    Backups,
    Settings,
}

/// Something only root can do.
#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    Scan,
    Sync(Vec<Target>),
    Restore(String, Target),
    Delete(String, Target),
    /// Turns the sync at startup on or off.
    Startup(bool),
}

impl Job {
    pub fn changes(&self, target: Target) -> bool {
        match self {
            Self::Scan | Self::Delete(..) | Self::Startup(_) => false,
            Self::Sync(targets) => targets.contains(&target),
            Self::Restore(_, restored) => *restored == target,
        }
    }
}

/// The question an open dialog asks.
#[derive(Debug, Clone)]
pub enum Ask {
    Delete {
        id: String,
        target: Target,
        name: SharedString,
        time: String,
    },
    Limit,
    Partition,
}

/// Something to say about the last job, for as long as the user stays where they are.
#[derive(Debug, Clone, PartialEq)]
pub enum Note {
    Cancelled,
    Failed(Job, Trouble),
    /// The name of the device that has its old key back.
    Restored(SharedString),
}

pub struct App {
    helper: Helper,
    pub settings: Settings,
    keep_settings: bool,
    pub page: Page,
    /// The last scan. `None` until the first one is done.
    pub answer: Option<Answer>,
    pub busy: Option<Job>,
    pub note: Option<Note>,
    pub selected: Option<Target>,
    /// In a narrow window the list and the device take turns.
    pub device_open: bool,
    pub order_open: bool,
    pub copied: bool,
    pub ask: Option<Ask>,
    pub dialog: Entity<DialogState>,
    pub system_colours: bool,
    pub scroll: ScrollHandle,
    pub focus: FocusHandle,
}

impl App {
    pub fn new(
        helper: Helper,
        settings: Settings,
        keep_settings: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_window_appearance(window, |this, window, cx| {
            this.follow_theme(appearance(window), cx);
        })
        .detach();
        // A row that had the focus is gone after it opened a device in a narrow window.
        // Without this the keyboard would stop working there.
        cx.on_focus_lost(window, |this, window, cx| this.focus.focus(window, cx))
            .detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut app = Self {
            helper,
            settings,
            keep_settings,
            page: Page::Devices,
            answer: None,
            busy: None,
            note: None,
            selected: None,
            device_open: false,
            order_open: false,
            copied: false,
            ask: None,
            dialog: cx.new(DialogState::new),
            system_colours: false,
            scroll: ScrollHandle::new(),
            focus,
        };
        app.follow_theme(appearance(window), cx);
        app.start(Job::Scan, cx);
        app
    }

    /// Changes the colours together with the desktop.
    pub fn watch_theme(window: &mut Window, cx: &mut Context<Self>) {
        let (sender, changes) = async_channel::bounded(1);
        // A full channel already means "look again", so a second message adds nothing.
        theme::watch(move || {
            !matches!(
                sender.try_send(()),
                Err(async_channel::TrySendError::Closed(()))
            )
        });
        cx.spawn_in(window, async move |this, cx| {
            while changes.recv().await.is_ok() {
                let done = this.update_in(cx, |this, window, cx| {
                    this.follow_theme(appearance(window), cx);
                });
                if done.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn follow_theme(&mut self, appearance: Appearance, cx: &mut Context<Self>) {
        let (theme, system) = theme::current(appearance);
        self.system_colours = system;
        if theme.colors != material_theme(cx).colors {
            set_material_theme(theme, cx);
        }
        cx.notify();
    }

    pub fn text(&self) -> &'static Text {
        self.settings.language().text()
    }

    // What was found

    /// The Windows the user picked, or else the first one that has paired something.
    pub fn windows(&self) -> Option<&Windows> {
        let all = &self.answer.as_ref()?.report.windows;
        let picked = self.settings.windows.as_ref();
        all.iter()
            .find(|windows| Some(&windows.name()) == picked)
            .or_else(|| all.iter().find(|windows| windows.has_pairings()))
            .or_else(|| all.first())
    }

    pub fn devices(&self) -> impl Iterator<Item = (Target, &Device)> {
        self.windows().into_iter().flat_map(|windows| {
            windows.adapters.iter().flat_map(|adapter| {
                adapter.devices.iter().map(|device| {
                    let target = Target {
                        adapter: adapter.address,
                        device: device.address,
                    };
                    (target, device)
                })
            })
        })
    }

    pub fn selected_device(&self) -> Option<(Target, &Device)> {
        self.devices()
            .find(|(target, _)| Some(*target) == self.selected)
    }

    pub fn hibernated(&self) -> bool {
        self.windows().is_some_and(|windows| windows.hibernated)
    }

    pub fn startup(&self) -> Option<bool> {
        self.answer.as_ref()?.startup
    }

    /// The devices "Sync all" is about.
    pub fn differing(&self) -> Vec<Target> {
        self.devices()
            .filter(|(_, device)| device.status == Status::Differ)
            .map(|(target, _)| target)
            .collect()
    }

    /// The backup made by the last change of this device. The newest one comes first.
    pub fn newest_backup(&self, target: Target) -> Option<&str> {
        let backups = &self.answer.as_ref()?.backups;
        backups
            .iter()
            .filter(|backup| backup.devices.iter().any(|saved| saved.target == target))
            .max_by_key(|backup| backup.made)
            .map(|backup| backup.id.as_str())
    }

    pub fn name(&self, name: Option<&str>) -> SharedString {
        match name.map(str::trim) {
            Some(name) if !name.is_empty() => name.to_owned().into(),
            _ => self.text().unnamed.into(),
        }
    }

    // What the user does

    pub fn start(&mut self, job: Job, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let arguments = self.arguments(&job);
        self.busy = Some(job.clone());
        self.note = None;
        self.copied = false;
        let helper = self.helper.clone();
        let work = cx
            .background_executor()
            .spawn(async move { helper(&arguments) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            // Fails only when the window is already closed.
            let _ = this.update(cx, |this, cx| this.finish(job, result, cx));
        })
        .detach();
        cx.notify();
    }

    fn arguments(&self, job: &Job) -> Vec<String> {
        let mut words: Vec<String> = match job {
            Job::Scan => vec!["scan".into()],
            Job::Sync(targets) => {
                let mut words = vec!["sync".to_owned()];
                words.extend(targets.iter().map(|target| target.device.to_string()));
                if let Some(windows) = self.windows() {
                    words.extend(["--windows".into(), windows.name()]);
                }
                words
            }
            Job::Restore(id, target) => {
                vec!["restore".into(), id.clone(), target.device.to_string()]
            }
            Job::Delete(id, target) => {
                vec!["delete".into(), id.clone(), target.device.to_string()]
            }
            Job::Startup(true) => {
                let mut words = vec!["startup".to_owned(), "on".into()];
                if let Some(windows) = self.windows() {
                    words.extend(["--windows".into(), windows.name()]);
                }
                words
            }
            Job::Startup(false) => vec!["startup".into(), "off".into()],
        };
        if matches!(job, Job::Sync(_) | Job::Restore(..)) && self.settings.keep > 0 {
            words.extend(["--keep".into(), self.settings.keep.to_string()]);
        }
        words
    }

    fn finish(&mut self, job: Job, result: Result<Answer, Trouble>, cx: &mut Context<Self>) {
        self.busy = None;
        match result {
            Ok(answer) => {
                self.answer = Some(answer);
                if let Job::Restore(_, target) = &job {
                    let name = self
                        .devices()
                        .find(|(found, _)| found == target)
                        .and_then(|(_, device)| device.name.as_deref());
                    self.note = Some(Note::Restored(self.name(name)));
                }
                self.select_something();
            }
            Err(trouble) if trouble.kind == Kind::Cancelled => self.note = Some(Note::Cancelled),
            Err(trouble) => {
                eprintln!("bluezdualpair: {}", trouble.detail);
                self.note = Some(Note::Failed(job, trouble));
            }
        }
        cx.notify();
    }

    /// Keeps the selection while the device is there. Otherwise the first device that
    /// needs a sync is the interesting one.
    fn select_something(&mut self) {
        if self.selected_device().is_none() {
            self.device_open = false;
            self.selected = self
                .differing()
                .first()
                .copied()
                .or_else(|| self.devices().next().map(|(target, _)| target));
        }
    }

    pub fn select(&mut self, target: Target, cx: &mut Context<Self>) {
        self.selected = Some(target);
        self.device_open = true;
        self.moved(cx);
    }

    pub fn open_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.order_open = false;
        self.device_open = false;
        self.moved(cx);
    }

    pub fn open_order(&mut self, cx: &mut Context<Self>) {
        self.order_open = true;
        self.moved(cx);
    }

    pub fn back(&mut self, cx: &mut Context<Self>) {
        if self.order_open {
            self.order_open = false;
        } else if self.device_open {
            self.device_open = false;
        } else {
            return;
        }
        self.moved(cx);
    }

    fn moved(&mut self, cx: &mut Context<Self>) {
        self.note = None;
        self.copied = false;
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    /// Moves the page up (-1) or down (1) by most of its height.
    pub fn scroll_page(&mut self, direction: f32, cx: &mut Context<Self>) {
        let mut at = self.scroll.offset();
        at.y -= self.scroll.bounds().size.height * 0.85 * direction;
        at.y = at.y.clamp(-self.scroll.max_offset().y, px(0.0));
        self.scroll.set_offset(at);
        cx.notify();
    }

    pub fn copy_details(&mut self, cx: &mut Context<Self>) {
        if let Some(Note::Failed(job, trouble)) = &self.note {
            let details = format!(
                "BluezDualPair {}\n{}\n{}",
                env!("CARGO_PKG_VERSION"),
                self.arguments(job).join(" "),
                trouble.detail
            );
            cx.write_to_clipboard(ClipboardItem::new_string(details));
            self.copied = true;
            cx.notify();
        }
    }

    pub fn open_dialog(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        self.ask = Some(ask);
        self.dialog.update(cx, |dialog, cx| dialog.open(window, cx));
        cx.notify();
    }

    pub fn set_language(&mut self, language: Language, cx: &mut Context<Self>) {
        self.settings.language = Some(language);
        self.save(cx);
    }

    pub fn set_limit(&mut self, keep: usize, cx: &mut Context<Self>) {
        self.settings.keep = keep;
        self.save(cx);
    }

    pub fn set_windows(&mut self, name: String, cx: &mut Context<Self>) {
        self.settings.windows = Some(name);
        self.selected = None;
        self.select_something();
        self.save(cx);
        // The service at startup has to use the same Windows.
        if self.startup() == Some(true) {
            self.start(Job::Startup(true), cx);
        }
    }

    fn save(&self, cx: &mut Context<Self>) {
        if self.keep_settings
            && let Err(error) = self.settings.save()
        {
            eprintln!("bluezdualpair: could not save the settings: {error}");
        }
        cx.notify();
    }
}

fn appearance(window: &Window) -> Appearance {
    use gpui::WindowAppearance::{Dark, Light, VibrantDark, VibrantLight};
    match window.appearance() {
        Light | VibrantLight => Appearance::Light,
        Dark | VibrantDark => Appearance::Dark,
    }
}

/// The teeth drawn for a device. They only depend on its address.
pub fn teeth(target: Target) -> (Teeth, Teeth) {
    (
        Teeth::from_words(&format!("windows {}", target.device)),
        Teeth::from_words(&format!("linux {}", target.device)),
    )
}
