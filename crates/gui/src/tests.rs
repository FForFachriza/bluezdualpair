//! Clicks and keys on the real pages, with made-up devices.

use crate::app::{self, App, Job, Note, Page};
use crate::helper::Kind;
use crate::sample::{self, GAMEPAD, HEADPHONES, KEYBOARD, MOUSE, target};
use crate::settings::Settings;
use crate::text::Language;
use bluezdualpair_core::scan::Status;
use gpui::{ElementId, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use gpui_material::test::TestWindowExt;
use std::sync::{Arc, Mutex};

struct Test<'a> {
    app: Entity<App>,
    cx: &'a mut VisualTestContext,
    calls: Arc<Mutex<Vec<String>>>,
}

impl<'a> Test<'a> {
    fn new(scene: &str, width: f32, cx: &'a mut TestAppContext) -> Self {
        cx.update(|cx| {
            gpui_material::init(Default::default(), cx);
            cx.bind_keys(app::keys());
        });
        let calls = Arc::new(Mutex::new(Vec::new()));
        let helper = sample::helper(scene, calls.clone());
        let settings = Settings {
            language: Some(Language::English),
            ..Settings::default()
        };
        let (app, cx) =
            cx.add_window_view(|window, cx| App::new(helper, settings, false, window, cx));
        cx.simulate_resize(size(px(width), px(900.0)));
        cx.run_until_parked();
        Self { app, cx, calls }
    }

    fn read<T>(&self, get: impl FnOnce(&App) -> T) -> T {
        self.app.read_with(self.cx, |app, _| get(app))
    }

    /// Clicks something this app draws itself.
    fn click(&mut self, selector: &'static str) {
        let place = self
            .cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is not there"));
        self.cx.simulate_click(place.center(), Modifiers::default());
        self.cx.run_until_parked();
    }

    /// Clicks a button of the component library.
    fn press(&mut self, id: impl Into<ElementId>) {
        let id = id.into();
        self.cx.update(|window, cx| window.click(id, cx));
        self.cx.run_until_parked();
    }

    fn there(&mut self, id: &'static str) -> bool {
        self.cx.run_until_parked();
        self.cx.update(|window, _| window.try_find(id).is_some())
    }

    fn keys(&mut self, keys: &str) {
        for key in keys.split(' ') {
            self.cx.update(|window, cx| window.press(key, cx));
            self.cx.run_until_parked();
        }
    }

    fn status(&self, last: u8) -> Status {
        self.read(|app| {
            let mut devices = app.devices();
            let found = devices.find(|(found, _)| *found == target(last));
            found.unwrap().1.status
        })
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

const WIDE: f32 = 1120.0;
const NARROW: f32 = 420.0;

#[gpui::test]
fn sync_one_device_and_take_it_back(cx: &mut TestAppContext) {
    let mut test = Test::new("differ", WIDE, cx);
    // The first device that needs a sync is open from the start.
    assert_eq!(test.read(|app| app.selected), Some(target(HEADPHONES)));
    test.press("sync");
    assert_eq!(test.status(HEADPHONES), Status::Match);
    assert_eq!(test.status(KEYBOARD), Status::Differ);
    test.press("restore");
    assert_eq!(test.status(HEADPHONES), Status::Differ);
    let calls = test.calls();
    assert_eq!(calls[0], "scan");
    assert_eq!(
        calls[1],
        "sync 00:00:5E:00:53:0A --windows nvme0n1p3 --keep 10"
    );
    // The backup of this sync, not one of the older ones.
    let newest = &test.read(|app| app.answer.clone()).unwrap().backups[1].id;
    assert_eq!(
        calls[2],
        format!("restore {newest} 00:00:5E:00:53:0A --keep 10")
    );
    assert_eq!(calls.len(), 3);
}

#[gpui::test]
fn sync_both_leaves_the_others_alone(cx: &mut TestAppContext) {
    let mut test = Test::new("differ", WIDE, cx);
    test.press("sync-all");
    assert_eq!(
        test.calls()[1],
        "sync 00:00:5E:00:53:0A 00:00:5E:00:53:1B --windows nvme0n1p3 --keep 10"
    );
    assert_eq!(test.status(GAMEPAD), Status::OnlyLinux);
    assert!(!test.there("sync-all"));
}

#[gpui::test]
fn only_a_device_with_different_keys_can_be_synced(cx: &mut TestAppContext) {
    let mut test = Test::new("others", WIDE, cx);
    for device in [
        "device 00:00:5E:00:53:0A",
        "device 00:00:5E:00:53:1B",
        "device 00:00:5E:00:53:2C",
        "device 00:00:5E:00:53:3D",
    ] {
        test.click(device);
        assert!(!test.there("sync"), "{device}");
        assert!(!test.there("sync-all"), "{device}");
    }
}

#[gpui::test]
fn hibernated_windows_asks_for_another_scan_first(cx: &mut TestAppContext) {
    let mut test = Test::new("hibernated", WIDE, cx);
    assert!(!test.there("sync-all"));
    test.press("scan-again");
    test.press("sync");
    assert_eq!(test.calls()[1], "scan");
    assert!(test.calls()[2].starts_with("sync 00:00:5E:00:53:0A"));
}

#[gpui::test]
fn a_failed_sync_is_explained_and_can_be_repeated(cx: &mut TestAppContext) {
    let mut test = Test::new("error", WIDE, cx);
    test.press("sync");
    assert!(test.read(|app| matches!(
        &app.note,
        Some(Note::Failed(Job::Sync(_), trouble)) if trouble.kind == Kind::RolledBack
    )));
    test.press("copy");
    let copied = test.cx.read_from_clipboard().unwrap().text().unwrap();
    assert!(copied.contains("Read-only file system"), "{copied}");
    test.press("again");
    assert_eq!(test.calls()[1], test.calls()[2]);
    // The message belongs to this device only.
    test.click("device 00:00:5E:00:53:2C");
    assert_eq!(test.read(|app| app.note.clone()), None);
}

#[gpui::test]
fn a_closed_password_window_is_no_error(cx: &mut TestAppContext) {
    let mut test = Test::new("cancelled", WIDE, cx);
    test.press("sync");
    assert_eq!(test.read(|app| app.note.clone()), Some(Note::Cancelled));
    assert_eq!(test.status(HEADPHONES), Status::Differ);
    assert!(test.there("sync"));
}

#[gpui::test]
fn without_a_password_there_is_a_way_to_try_again(cx: &mut TestAppContext) {
    let mut test = Test::new("locked", WIDE, cx);
    assert_eq!(test.calls(), ["scan"]);
    test.press("scan");
    assert_eq!(test.calls(), ["scan", "scan"]);
}

#[gpui::test]
fn deleting_a_backup_asks_first(cx: &mut TestAppContext) {
    let mut test = Test::new("differ", WIDE, cx);
    test.click("page Backups");
    let count = |test: &Test| test.read(|app| app.answer.as_ref().unwrap().backups.len());
    assert_eq!(count(&test), 3);
    let backup = test.read(|app| app.answer.as_ref().unwrap().backups[0].clone());
    let delete = format!(
        "delete {} {} {}",
        backup.id, backup.devices[0].target.adapter, backup.devices[0].target.device
    );
    test.press(gpui::SharedString::from(delete.clone()));
    assert!(
        test.app
            .read_with(test.cx, |app, cx| app.dialog.read(cx).is_open())
    );
    test.keys("escape");
    assert!(
        !test
            .app
            .read_with(test.cx, |app, cx| app.dialog.read(cx).is_open())
    );
    assert_eq!(count(&test), 3);
    assert_eq!(test.calls().len(), 1);

    test.press(gpui::SharedString::from(delete));
    test.press("confirm");
    assert_eq!(count(&test), 2);
    assert_eq!(
        test.calls()[1],
        format!("delete {} {}", backup.id, backup.devices[0].target.device)
    );
}

#[gpui::test]
fn settings_change_what_is_kept_and_which_windows_is_used(cx: &mut TestAppContext) {
    let mut test = Test::new("two", WIDE, cx);
    test.click("page Settings");
    test.press("limit");
    test.click("choice All of them");
    assert_eq!(test.read(|app| app.settings.keep), 0);
    test.press("partition");
    test.click("choice sda2");
    assert_eq!(test.read(|app| app.windows().unwrap().name()), "sda2");
    assert_eq!(test.read(|app| app.selected), Some(target(0x4E)));
    test.click("language Indonesia");
    assert_eq!(test.read(|app| app.text().devices), "Perangkat");
}

#[gpui::test]
fn startup_is_off_until_it_is_turned_on(cx: &mut TestAppContext) {
    let mut test = Test::new("two", WIDE, cx);
    test.click("page Settings");
    assert_eq!(test.read(App::startup), Some(false));
    // A choice of Windows alone doesn't ask for a password.
    test.press("partition");
    test.click("choice sda2");
    assert_eq!(test.calls(), ["scan"]);
    test.press("startup");
    assert_eq!(test.read(App::startup), Some(true));
    assert_eq!(test.calls()[1], "startup on --windows sda2");
    // The service follows the choice once it is on.
    test.press("partition");
    test.click("choice nvme0n1p3");
    assert_eq!(test.calls()[2], "startup on --windows nvme0n1p3");
    test.press("startup");
    assert_eq!(test.read(App::startup), Some(false));
    assert_eq!(test.calls()[3], "startup off");
}

#[gpui::test]
fn without_a_password_startup_stays_off(cx: &mut TestAppContext) {
    let mut test = Test::new("cancelled", WIDE, cx);
    test.click("page Settings");
    test.press("startup");
    assert_eq!(test.read(App::startup), Some(false));
    assert_eq!(test.read(|app| app.note.clone()), Some(Note::Cancelled));
}

#[gpui::test]
fn everything_works_with_the_keyboard(cx: &mut TestAppContext) {
    let mut test = Test::new("differ", WIDE, cx);
    // Three pages, scan again, sync both, then the devices.
    test.keys("tab tab tab tab tab tab tab enter");
    assert_eq!(test.read(|app| app.selected), Some(target(KEYBOARD)));
    test.keys("shift-tab space");
    assert_eq!(test.read(|app| app.selected), Some(target(HEADPHONES)));
    // Past the other three devices to the main button.
    test.keys("tab tab tab tab enter");
    assert_eq!(test.status(HEADPHONES), Status::Match);
    test.keys("f5");
    assert_eq!(test.calls().last().unwrap(), "scan");
    test.keys("tab");
    assert_eq!(test.read(|app| app.page), Page::Devices);
}

#[gpui::test]
fn a_narrow_window_shows_one_thing_at_a_time(cx: &mut TestAppContext) {
    let mut test = Test::new("differ", NARROW, cx);
    assert!(!test.there("sync"));
    test.click("device 00:00:5E:00:53:0A");
    assert!(test.cx.debug_bounds("device 00:00:5E:00:53:0A").is_none());
    test.press("sync");
    assert_eq!(test.status(HEADPHONES), Status::Match);
    test.press("back");
    test.click("device 00:00:5E:00:53:2C");
    assert_eq!(test.read(|app| app.selected), Some(target(MOUSE)));
    test.keys("escape");
    assert!(!test.read(|app| app.device_open));
    test.click("page Backups");
    assert_eq!(test.read(|app| app.page), Page::Backups);
}

#[gpui::test]
fn the_pairing_order_opens_and_closes(cx: &mut TestAppContext) {
    let mut test = Test::new("differ", WIDE, cx);
    test.press("order");
    assert!(test.read(|app| app.order_open));
    test.press("done");
    assert!(!test.read(|app| app.order_open));
}

#[gpui::test]
fn one_job_at_a_time(cx: &mut TestAppContext) {
    let test = Test::new("differ", WIDE, cx);
    test.app.update(test.cx, |app, cx| {
        app.start(Job::Scan, cx);
        app.start(Job::Sync(vec![target(HEADPHONES)]), cx);
    });
    test.cx.run_until_parked();
    assert_eq!(test.calls(), ["scan", "scan"]);
}
