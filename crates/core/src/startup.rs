//! Syncs new Windows keys while the computer starts, before Bluetooth runs. Off until the
//! user turns it on. It is more careful than a sync by hand, because nobody is watching.

use crate::change::{
    Action, Changed, Paths, Service, Systemd, Target, change, one_windows, private_dir, remember,
    remembered, write,
};
use crate::hive::Adapters;
use crate::scan::{self, Found, Status};
use crate::{Error, Result, Secret, bluez};
use std::fs;
use std::io::ErrorKind;
use std::process::Command;

const UNIT: &str = "bluezdualpair.service";
/// Holds the serial number of the chosen Windows. Missing when there is only one.
const CHOICE: &str = "startup-windows";

/// `None` when the service is not installed.
pub fn is_on() -> Option<bool> {
    let output = Command::new("/usr/bin/systemctl")
        .args(["is-enabled", UNIT])
        .output()
        .ok()?;
    match String::from_utf8_lossy(&output.stdout).trim() {
        "enabled" => Some(true),
        "disabled" => Some(false),
        _ => None,
    }
}

/// Turns it on for the Windows on this partition, or the only Windows there is.
pub fn turn_on(windows: Option<&str>) -> Result<()> {
    let paths = Paths::default();
    let (found, _) = scan::find_windows()?;
    let several = found.iter().filter(|w| !w.pairings.is_empty()).count() > 1;
    // Without any pairing there is nothing to choose yet.
    let chosen = if windows.is_some() || several {
        Some(one_windows(found, windows)?)
    } else {
        found.into_iter().next()
    };
    private_dir(&paths.own)?;
    let choice = paths.own.join(CHOICE);
    match &chosen {
        Some(windows) if several => {
            write(&choice, &format!("{:016X}", windows.partition.serial))?;
        }
        _ => match fs::remove_file(&choice) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                return Err(Error::io(choice.display(), e));
            }
            _ => {}
        },
    }
    if let Some(windows) = chosen {
        let linux = bluez::read_pairings(&paths.bluez)?;
        new_keys(&paths, &windows.pairings, &linux)?;
    }
    Systemd::run_for("enable", UNIT)
}

pub fn turn_off() -> Result<()> {
    Systemd::run_for("disable", UNIT)
}

/// What the service does. `None` when there was no new key.
pub fn run() -> Result<Option<Changed>> {
    let paths = Paths::default();
    let linux = bluez::read_pairings(&paths.bluez)?;
    let (mut found, _) = scan::find_windows()?;
    let choice = paths.own.join(CHOICE);
    match fs::read_to_string(&choice) {
        Ok(serial) => found.retain(|windows| is_serial(windows, &serial)),
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(Error::io(choice.display(), e)),
    }
    let windows = one_windows(found, None)?;
    if windows.hibernated {
        return Err(Error::Refused(
            "Windows is hibernated or uses Fast Startup, so its keys may be old".into(),
        ));
    }
    let keys = new_keys(&paths, &windows.pairings, &linux)?;
    if keys.is_empty() {
        return Ok(None);
    }
    change(&paths, &mut NotStarted(Systemd), Action::Startup, &keys).map(Some)
}

fn is_serial(windows: &Found, serial: &str) -> bool {
    u64::from_str_radix(serial.trim(), 16) == Ok(windows.partition.serial)
}

/// Keys that Windows made since the last sync. A key that was copied before and is not in
/// Linux any more was replaced there, by a new pairing or a restore, and stays that way.
pub fn new_keys(
    paths: &Paths,
    windows: &Adapters,
    linux: &Adapters,
) -> Result<Vec<(Target, Secret)>> {
    let mut keys = Vec::new();
    for (adapter, devices) in windows {
        for (device, pairing) in devices {
            let target = Target {
                adapter: *adapter,
                device: *device,
            };
            let in_linux = linux.get(adapter).and_then(|devices| devices.get(device));
            let Some(key) = &pairing.link_key else {
                continue;
            };
            let known = remembered(paths, target).is_some_and(|known| known == *key);
            match scan::status(Some(pairing), in_linux) {
                Status::Match if !known => remember(paths, target, key)?,
                Status::Differ if !known => keys.push((target, key.clone())),
                _ => {}
            }
        }
    }
    Ok(keys)
}

/// Bluetooth is waiting for this program at startup. Stopping it now would cancel its own
/// start, so it is never touched, and a Bluetooth that runs already is left alone.
struct NotStarted(Systemd);

impl Service for NotStarted {
    fn is_active(&mut self) -> Result<bool> {
        self.0.is_active()
    }

    fn stop(&mut self) -> Result<()> {
        if self.0.is_active()? {
            return Err(Error::Refused("Bluetooth is running already".into()));
        }
        Ok(())
    }

    fn start(&mut self) -> Result<()> {
        Ok(())
    }
}
