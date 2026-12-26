//! Changes a made-up copy of BlueZ's folder. The real one and the real service are
//! never touched.

use bluezdualpair_core::change::{Paths, Service, Target, change, list_backups_in, restore_in};
use bluezdualpair_core::{Error, Mac, Result, Secret};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// Bluetooth that can be restarted by someone else, the way D-Bus does it.
struct Fake {
    active: bool,
    starts: u32,
    /// How often another program starts it while it should be stopped.
    woken: u32,
    /// Files it writes when it is woken, with the old content it still had in memory.
    writes_back: Vec<(PathBuf, String)>,
    fail_stop: bool,
}

impl Fake {
    fn new() -> Self {
        Self {
            active: true,
            starts: 0,
            woken: 0,
            writes_back: Vec::new(),
            fail_stop: false,
        }
    }
}

impl Service for Fake {
    fn is_active(&mut self) -> Result<bool> {
        if !self.active && self.woken > 0 {
            self.woken -= 1;
            self.active = true;
            for (path, content) in &self.writes_back {
                fs::write(path, content).unwrap();
            }
        }
        Ok(self.active)
    }
    fn stop(&mut self) -> Result<()> {
        if self.fail_stop {
            return Err(Error::Service {
                action: "stop".into(),
                detail: "test".into(),
            });
        }
        self.active = false;
        Ok(())
    }
    fn start(&mut self) -> Result<()> {
        self.active = true;
        self.starts += 1;
        Ok(())
    }
}

struct Setup {
    _dir: tempfile::TempDir,
    paths: Paths,
}

const DEVICES: [&str; 2] = ["11:22:33:44:55:66", "11:22:33:44:55:77"];

fn target(device: &str) -> Target {
    Target {
        adapter: Mac::parse("0A:0B:0C:0D:0E:0F").unwrap(),
        device: Mac::parse(device).unwrap(),
    }
}

fn key(byte: u8) -> Secret {
    Secret::from_bytes(&[byte; 16]).unwrap()
}

fn info(byte: u8) -> String {
    let key = format!("{byte:02X}").repeat(16);
    format!("[General]\nName=Headset\nTrusted=true\n\n[LinkKey]\nKey={key}\nType=4\nPINLength=0\n")
}

impl Setup {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths {
            bluez: dir.path().join("bluetooth"),
            own: dir.path().join("own"),
        };
        let setup = Self { _dir: dir, paths };
        for device in DEVICES {
            let path = setup.info(device);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, info(0x11)).unwrap();
        }
        setup
    }
    fn info(&self, device: &str) -> PathBuf {
        self.paths
            .bluez
            .join("0A:0B:0C:0D:0E:0F")
            .join(device)
            .join("info")
    }
    fn content(&self, device: &str) -> String {
        fs::read_to_string(self.info(device)).unwrap()
    }
}

#[test]
fn a_change_and_its_restore() {
    let setup = Setup::new();
    let mut service = Fake::new();
    let keys = [(target(DEVICES[0]), key(0x22))];
    let changed = change(&setup.paths, &mut service, &keys).unwrap();
    assert_eq!(setup.content(DEVICES[0]), info(0x22));
    assert_eq!(setup.content(DEVICES[1]), info(0x11), "not asked for");
    assert!(service.active);

    let saved = setup.paths.own.join("backups").join(&changed.backup);
    let mode = |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&setup.info(DEVICES[0])), 0o600);
    assert_eq!(mode(&setup.paths.own), 0o700);
    assert_eq!(mode(&saved), 0o700);
    assert_eq!(
        mode(
            &saved
                .join("0A:0B:0C:0D:0E:0F")
                .join(DEVICES[0])
                .join("info")
        ),
        0o600
    );

    restore_in(&setup.paths, &mut service, &changed.backup).unwrap();
    assert_eq!(setup.content(DEVICES[0]), info(0x11));
    assert_eq!(list_backups_in(&setup.paths).unwrap().len(), 2);
    let files = fs::read_dir(setup.info(DEVICES[0]).parent().unwrap()).unwrap();
    assert_eq!(files.count(), 1, "no temporary file left");
}

#[test]
fn bluetooth_that_wakes_up_does_not_win() {
    let setup = Setup::new();
    let mut service = Fake::new();
    service.woken = 2;
    service.writes_back = vec![(setup.info(DEVICES[0]), info(0x11))];
    change(
        &setup.paths,
        &mut service,
        &[(target(DEVICES[0]), key(0x22))],
    )
    .unwrap();
    assert_eq!(setup.content(DEVICES[0]), info(0x22));
}

#[test]
fn bluetooth_that_never_stays_off_rolls_back() {
    let setup = Setup::new();
    let mut service = Fake::new();
    service.woken = 100;
    let result = change(
        &setup.paths,
        &mut service,
        &[(target(DEVICES[0]), key(0x22))],
    );
    assert!(
        matches!(result, Err(Error::RolledBack { .. })),
        "{result:?}"
    );
    assert_eq!(setup.content(DEVICES[0]), info(0x11));
    assert!(service.active);
}

#[test]
fn a_failed_write_puts_every_key_back() {
    let setup = Setup::new();
    let mut service = Fake::new();
    // The second device can't be written: a folder is in the way of the temporary file.
    let blocker = setup.info(DEVICES[1]).with_extension("bluezdualpair");
    fs::create_dir(&blocker).unwrap();
    let keys = DEVICES.map(|device| (target(device), key(0x22)));
    assert!(matches!(
        change(&setup.paths, &mut service, &keys),
        Err(Error::RolledBack { .. })
    ));
    for device in DEVICES {
        assert_eq!(setup.content(device), info(0x11));
    }
    assert!(service.active, "Bluetooth must run again");
}

#[test]
fn problems_before_writing_change_nothing() {
    let setup = Setup::new();
    let mut service = Fake::new();
    let keys = [
        (target(DEVICES[0]), key(0x22)),
        (target("11:22:33:44:55:88"), key(0x22)),
    ];
    assert!(change(&setup.paths, &mut service, &keys).is_err());
    assert_eq!(setup.content(DEVICES[0]), info(0x11));
    assert!(service.active);

    service.fail_stop = true;
    assert!(change(&setup.paths, &mut service, &keys[..1]).is_err());
    assert_eq!(setup.content(DEVICES[0]), info(0x11));
}

#[test]
fn bluetooth_that_was_off_stays_off() {
    let setup = Setup::new();
    let mut service = Fake::new();
    service.active = false;
    change(
        &setup.paths,
        &mut service,
        &[(target(DEVICES[0]), key(0x22))],
    )
    .unwrap();
    assert_eq!(service.starts, 0);
}

#[test]
fn restore_accepts_only_a_listed_backup() {
    let setup = Setup::new();
    for id in ["", "..", "../../bluetooth", "20200101T000000000Z"] {
        assert!(matches!(
            restore_in(&setup.paths, &mut Fake::new(), id),
            Err(Error::Refused(_))
        ));
    }
}
