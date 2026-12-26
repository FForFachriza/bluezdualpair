//! Which keys are copied while nobody is watching.

use bluezdualpair_core::change::{Action, Paths, Service, Target, change};
use bluezdualpair_core::hive::{Adapters, Pairing};
use bluezdualpair_core::startup::new_keys;
use bluezdualpair_core::{Mac, Result, Secret, bluez};
use std::collections::BTreeMap;
use std::fs;
use std::time::{Duration, SystemTime};

struct Stopped;

impl Service for Stopped {
    fn is_active(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn stop(&mut self) -> Result<()> {
        Ok(())
    }
    fn start(&mut self) -> Result<()> {
        panic!("it did not run before")
    }
}

const ADAPTER: &str = "0A:0B:0C:0D:0E:0F";
const DEVICE: &str = "11:22:33:44:55:66";

struct Setup {
    _dir: tempfile::TempDir,
    paths: Paths,
    target: Target,
}

fn key(byte: u8) -> Secret {
    Secret::from_bytes(&[byte; 16]).unwrap()
}

impl Setup {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let setup = Self {
            paths: Paths {
                bluez: dir.path().join("bluetooth"),
                own: dir.path().join("own"),
            },
            _dir: dir,
            target: Target {
                adapter: Mac::parse(ADAPTER).unwrap(),
                device: Mac::parse(DEVICE).unwrap(),
            },
        };
        fs::create_dir_all(&setup.paths.own).unwrap();
        setup.pair_in_linux(0x11);
        setup
    }

    fn pair_in_linux(&self, byte: u8) {
        let device = self.paths.bluez.join(ADAPTER).join(DEVICE);
        fs::create_dir_all(&device).unwrap();
        let key = format!("{byte:02X}").repeat(16);
        fs::write(device.join("info"), format!("[LinkKey]\nKey={key}\n")).unwrap();
    }

    /// The keys to copy when Windows has this one, paired so long after Linux.
    fn new_keys(&self, byte: u8, later: Duration) -> Vec<(Target, Secret)> {
        let pairing = Pairing {
            link_key: Some(key(byte)),
            time: Some(SystemTime::now() + later),
            ..Pairing::default()
        };
        let devices = BTreeMap::from([(self.target.device, pairing)]);
        let windows = Adapters::from([(self.target.adapter, devices)]);
        let linux = bluez::read_pairings(&self.paths.bluez).unwrap();
        new_keys(&self.paths, &windows, &linux).unwrap()
    }

    fn change(&self, action: Action, byte: u8) {
        let keys = [(self.target, key(byte))];
        change(&self.paths, &mut Stopped, action, &keys).unwrap();
    }
}

const HOUR: Duration = Duration::from_secs(3600);

#[test]
fn a_new_windows_key_is_copied_once() {
    let setup = Setup::new();
    assert_eq!(setup.new_keys(0x22, HOUR), [(setup.target, key(0x22))]);
    setup.change(Action::Startup, 0x22);
    assert!(setup.new_keys(0x22, HOUR).is_empty());
    // Paired in Linux again. Windows still has the key that was copied before.
    setup.pair_in_linux(0x33);
    assert!(setup.new_keys(0x22, HOUR).is_empty());
    // Paired in Windows again.
    assert_eq!(setup.new_keys(0x44, HOUR), [(setup.target, key(0x44))]);
}

#[test]
fn a_restore_is_not_undone() {
    // With a sync from before this was remembered, and with one from after.
    for memory in [false, true] {
        let setup = Setup::new();
        setup.change(Action::Sync, 0x22);
        if !memory {
            fs::remove_dir_all(setup.paths.own.join("copied")).unwrap();
        }
        setup.change(Action::Restore, 0x11);
        assert!(setup.new_keys(0x22, HOUR).is_empty());
        setup.change(Action::Restore, 0x55);
        assert!(setup.new_keys(0x22, HOUR).is_empty());
    }
}

#[test]
fn a_key_that_matches_already_counts_as_copied() {
    let setup = Setup::new();
    assert!(setup.new_keys(0x11, HOUR).is_empty());
    setup.pair_in_linux(0x33);
    assert!(setup.new_keys(0x11, HOUR).is_empty());
}

#[test]
fn a_later_pairing_in_linux_wins() {
    let setup = Setup::new();
    let linux = bluez::read_pairings(&setup.paths.bluez).unwrap();
    let known = linux[&setup.target.adapter][&setup.target.device].time;
    // Some file systems don't say when a folder was made. Then only the memory helps.
    if known.is_some() {
        let past = SystemTime::now() - HOUR;
        let pairing = Pairing {
            link_key: Some(key(0x22)),
            time: Some(past),
            ..Pairing::default()
        };
        let devices = BTreeMap::from([(setup.target.device, pairing)]);
        let windows = Adapters::from([(setup.target.adapter, devices)]);
        assert!(new_keys(&setup.paths, &windows, &linux).unwrap().is_empty());
    }
}
