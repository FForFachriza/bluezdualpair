//! Made-up devices, for tests and screenshots. Nothing here touches the real system.

use crate::helper::{Helper, Kind as Trouble, Trouble as Failure};
use bluezdualpair_core::Mac;
use bluezdualpair_core::change::{Action, Backup, Changed, Saved, Target};
use bluezdualpair_core::hive::Kind;
use bluezdualpair_core::reply::Answer;
use bluezdualpair_core::scan::{Adapter, Device, Reason, Report, Skipped, Status, Windows};
use chrono::{DateTime, Duration, Utc};
use std::sync::{Arc, Mutex};

pub fn mac(last: u8) -> Mac {
    Mac::parse(&format!("00005E0053{last:02X}")).unwrap_or_else(|| unreachable!())
}

pub fn target(last: u8) -> Target {
    Target {
        adapter: mac(0xFF),
        device: mac(last),
    }
}

pub const HEADPHONES: u8 = 0x0A;
pub const KEYBOARD: u8 = 0x1B;
pub const MOUSE: u8 = 0x2C;
pub const GAMEPAD: u8 = 0x3D;

fn device(last: u8, name: &str, kind: Kind, status: Status) -> Device {
    Device {
        address: mac(last),
        name: Some(name.to_owned()),
        kind,
        status,
    }
}

fn windows(device: &str, devices: Vec<Device>) -> Windows {
    Windows {
        device: device.into(),
        size: 200_000_000_000,
        hibernated: false,
        adapters: vec![Adapter {
            address: mac(0xFF),
            devices,
        }],
    }
}

fn backup(made: DateTime<Utc>, before: Action, device: &Device) -> Backup {
    Backup {
        id: made.format("%Y%m%dT%H%M%S%3fZ").to_string(),
        made,
        before: Some(before),
        devices: vec![Saved {
            target: Target {
                adapter: mac(0xFF),
                device: device.address,
            },
            name: device.name.clone(),
            kind: device.kind,
        }],
    }
}

pub fn answer(scene: &str) -> Answer {
    let mut devices = vec![
        device(
            HEADPHONES,
            "Space Travel 2",
            Kind::Headphones,
            Status::Differ,
        ),
        device(KEYBOARD, "Keychron K3", Kind::Keyboard, Status::Differ),
        device(MOUSE, "MX Master 3S", Kind::Mouse, Status::Match),
        device(GAMEPAD, "8BitDo Ultimate", Kind::Gamepad, Status::OnlyLinux),
    ];
    let mut backups = vec![
        backup(Utc::now() - Duration::days(2), Action::Sync, &devices[2]),
        backup(Utc::now() - Duration::days(9), Action::Restore, &devices[0]),
        backup(
            Utc::now() - Duration::days(9) - Duration::minutes(3),
            Action::Sync,
            &devices[0],
        ),
    ];
    let mut report = Report {
        windows: Vec::new(),
        skipped: Vec::new(),
    };
    match scene {
        "missing" => {
            let skipped = |device: &str, size, reason| Skipped {
                device: device.into(),
                size,
                reason,
            };
            report.skipped = vec![
                skipped("/dev/nvme0n1p3", 200_000_000_000, Reason::Bitlocker),
                skipped("/dev/nvme0n1p4", 253_000_000_000, Reason::NoWindows),
                skipped("/dev/sda1", 1_800_000_000_000, Reason::NoWindows),
            ];
            return Answer {
                changed: None,
                report,
                backups,
                startup: Some(false),
            };
        }
        "order" => {
            devices.clear();
            backups.clear();
        }
        "others" => {
            devices[0].status = Status::WindowsOutdated;
            devices[1].status = Status::LowEnergy;
            devices[2].status = Status::OnlyWindows;
            devices[2].name = None;
        }
        "two" => report.windows.push(windows(
            "/dev/sda2",
            vec![device(0x4E, "Galaxy Buds", Kind::Headphones, Status::Match)],
        )),
        _ => {}
    }
    report.windows.insert(0, windows("/dev/nvme0n1p3", devices));
    report.windows[0].hibernated = scene == "hibernated";
    Answer {
        changed: None,
        report,
        backups,
        startup: Some(false),
    }
}

/// Does what the real tool does, to the sample.
pub fn helper(scene: &str, calls: Arc<Mutex<Vec<String>>>) -> Helper {
    let state = Mutex::new(answer(scene));
    let scene = scene.to_owned();
    Arc::new(move |arguments| {
        let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
        if let Ok(mut calls) = calls.lock() {
            calls.push(words.join(" "));
        }
        let fail = |kind, detail: &str| {
            Err(Failure {
                kind,
                detail: detail.to_owned(),
            })
        };
        match (scene.as_str(), words[0]) {
            ("locked", _) => return fail(Trouble::Cancelled, ""),
            ("cancelled", "sync" | "restore" | "startup") => return fail(Trouble::Cancelled, ""),
            ("denied", _) => return fail(Trouble::Denied, "Not authorized"),
            ("error", "sync" | "restore") => {
                return fail(
                    Trouble::RolledBack,
                    "/var/lib/bluetooth: Read-only file system (os error 30)",
                );
            }
            ("slow", _) => std::thread::sleep(std::time::Duration::from_secs(600)),
            ("slow-sync", "sync") => std::thread::sleep(std::time::Duration::from_secs(600)),
            _ => {}
        }
        let Ok(mut state) = state.lock() else {
            return fail(Trouble::Other, "broken sample");
        };
        let state = &mut *state;
        state.changed = None;
        let mut change = |wanted: &[&str], status, action| {
            for device in state
                .report
                .windows
                .iter_mut()
                .flat_map(|windows| &mut windows.adapters)
                .flat_map(|adapter| &mut adapter.devices)
                .filter(|device| wanted.contains(&device.address.to_string().as_str()))
            {
                device.status = status;
                let backup = backup(Utc::now(), action, device);
                state.changed = Some(Changed {
                    backup: backup.id.clone(),
                    devices: vec![backup.devices[0].target],
                });
                state.backups.insert(0, backup);
            }
        };
        match words.as_slice() {
            ["sync", devices @ ..] => change(devices, Status::Match, Action::Sync),
            ["restore", _, device, ..] => change(&[*device], Status::Differ, Action::Restore),
            ["startup", on, ..] => state.startup = Some(*on == "on"),
            ["delete", id, _] => state.backups.retain(|backup| backup.id != *id),
            _ => {}
        }
        Ok(state.clone())
    })
}
