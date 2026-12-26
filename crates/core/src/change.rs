//! Writes link keys to BlueZ. Every change makes a backup first, happens while
//! Bluetooth is stopped, and is undone if any part of it fails.

use crate::bluez::{self, parse_info, with_link_key};
use crate::hive::Kind;
use crate::scan::{self, Status};
use crate::{Error, Mac, Result, Secret};
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

const OWN_DIR: &str = "/var/lib/bluezdualpair";
const ID_FORMAT: &str = "%Y%m%dT%H%M%S%3fZ";

/// What a change needs from the Bluetooth service.
pub trait Service {
    fn is_active(&mut self) -> Result<bool>;
    fn stop(&mut self) -> Result<()>;
    fn start(&mut self) -> Result<()>;
}

pub struct Systemd;

impl Systemd {
    fn run(action: &str) -> Result<()> {
        Self::run_for(action, "bluetooth.service")
    }

    pub(crate) fn run_for(action: &str, unit: &str) -> Result<()> {
        let fail = |detail: String| Error::Service {
            action: format!("{action} {unit}"),
            detail,
        };
        let output = Command::new("/usr/bin/systemctl")
            .args([action, unit])
            .output()
            .map_err(|e| fail(e.to_string()))?;
        if output.status.success() {
            Ok(())
        } else {
            let detail = String::from_utf8_lossy(&output.stderr);
            Err(fail(detail.trim().to_owned()))
        }
    }
}

impl Service for Systemd {
    fn is_active(&mut self) -> Result<bool> {
        match Self::run("is-active") {
            Ok(()) => Ok(true),
            // systemctl answers "no" without a message. A real problem has one.
            Err(Error::Service { detail, .. }) if detail.is_empty() => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn stop(&mut self) -> Result<()> {
        Self::run("stop")
    }

    fn start(&mut self) -> Result<()> {
        // systemd refuses a service that was started five times in ten seconds. After a few
        // quick changes in a row that would leave Bluetooth off.
        Self::run("start").or_else(|_| {
            Self::run("reset-failed")?;
            Self::run("start")
        })
    }
}

/// One device on one adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Target {
    pub adapter: Mac,
    pub device: Mac,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Changed {
    pub backup: String,
    pub devices: Vec<Target>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Backup {
    pub id: String,
    pub made: DateTime<Utc>,
    pub before: Option<Action>,
    pub devices: Vec<Saved>,
}

/// One old key in a backup.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Saved {
    #[serde(flatten)]
    pub target: Target,
    pub name: Option<String>,
    pub kind: Kind,
}

/// Why a key was about to change when the backup was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Sync,
    /// A sync while the computer was starting.
    Startup,
    Restore,
}

impl Action {
    const FILE: &str = "before";

    fn word(self) -> &'static str {
        match self {
            Self::Sync => "sync",
            Self::Startup => "startup",
            Self::Restore => "restore",
        }
    }

    fn read(backup: &Path) -> Option<Self> {
        let word = fs::read_to_string(backup.join(Self::FILE)).ok()?;
        [Self::Sync, Self::Startup, Self::Restore]
            .into_iter()
            .find(|action| action.word() == word.trim())
    }
}

/// What to copy from Windows.
#[derive(Debug, Default)]
pub struct Request {
    /// Empty means every device whose keys differ.
    pub only: Vec<Mac>,
    /// Also copy keys that look older than the pairing in Linux.
    pub force: bool,
    /// The partition of the Windows to use, such as `nvme0n1p3`. Needed only when there
    /// is more than one.
    pub windows: Option<String>,
}

/// Where the files live. Tests point this at a temporary folder.
pub struct Paths {
    pub bluez: PathBuf,
    pub own: PathBuf,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            bluez: bluez::STATE_DIR.into(),
            own: OWN_DIR.into(),
        }
    }
}

/// Copies keys from Windows to Linux.
pub fn apply(request: &Request) -> Result<Option<Changed>> {
    let paths = Paths::default();
    let linux = bluez::read_pairings(&paths.bluez)?;
    let windows = one_windows(scan::find_windows()?.0, request.windows.as_deref())?;
    let keys = choose(&windows.pairings, &linux, &request.only, request.force)?;
    if keys.is_empty() {
        return Ok(None);
    }
    change(&paths, &mut Systemd, Action::Sync, &keys).map(Some)
}

/// The Windows on this partition, or the only one that has paired something.
pub(crate) fn one_windows(
    mut found: Vec<scan::Found>,
    wanted: Option<&str>,
) -> Result<scan::Found> {
    let name = |windows: &scan::Found| scan::partition_name(&windows.partition.device);
    match wanted {
        Some(wanted) => found.retain(|windows| name(windows) == wanted),
        None => found.retain(|windows| !windows.pairings.is_empty()),
    }
    if found.len() > 1 {
        let names: Vec<_> = found.iter().map(name).collect();
        return Err(Error::Refused(format!(
            "there is more than one Windows with Bluetooth pairings. Choose one with --windows ({})",
            names.join(", ")
        )));
    }
    found.pop().ok_or_else(|| {
        Error::Refused(match wanted {
            Some(wanted) => format!("there is no readable Windows on {wanted}"),
            None => "no readable Windows with Bluetooth pairings was found".into(),
        })
    })
}

fn choose(
    windows: &crate::hive::Adapters,
    linux: &crate::hive::Adapters,
    only: &[Mac],
    force: bool,
) -> Result<Vec<(Target, Secret)>> {
    let mut keys = Vec::new();
    let mut seen = Vec::new();
    for (adapter, devices) in windows {
        for (device, pairing) in devices {
            if !only.is_empty() && !only.contains(device) {
                continue;
            }
            seen.push(*device);
            let in_linux = linux.get(adapter).and_then(|devices| devices.get(device));
            let wanted = match scan::status(Some(pairing), in_linux) {
                Status::Differ => true,
                Status::WindowsOutdated if force => true,
                Status::WindowsOutdated if !only.is_empty() => {
                    return Err(Error::Refused(format!(
                        "{device} was paired in Linux after the last pairing in Windows, so its Windows key no longer works. Pair it in Windows again, then sync. Nothing was changed"
                    )));
                }
                Status::OnlyWindows if !only.is_empty() => {
                    return Err(Error::Refused(format!(
                        "{device} is not paired in Linux. Pair it in Linux first, then in Windows, then sync. Nothing was changed"
                    )));
                }
                Status::LowEnergy if !only.is_empty() => {
                    return Err(Error::Refused(format!(
                        "{device} uses Bluetooth Low Energy, which is not supported yet. Nothing was changed"
                    )));
                }
                _ => false,
            };
            if let (true, Some(key)) = (wanted, &pairing.link_key) {
                let target = Target {
                    adapter: *adapter,
                    device: *device,
                };
                keys.push((target, key.clone()));
            }
        }
    }
    match only.iter().find(|device| !seen.contains(device)) {
        Some(device) => Err(Error::Refused(format!(
            "{device} is not paired in Windows. Nothing was changed"
        ))),
        None => Ok(keys),
    }
}

/// Puts back the keys of a backup, or only the key of one device. The keys it replaces
/// are backed up too, so a restore can be undone the same way.
pub fn restore(id: &str, only: Option<Mac>) -> Result<Changed> {
    restore_in(&Paths::default(), &mut Systemd, id, only)
}

pub fn restore_in(
    paths: &Paths,
    service: &mut dyn Service,
    id: &str,
    only: Option<Mac>,
) -> Result<Changed> {
    let (root, targets) = saved_in(paths, id, only)?;
    let mut keys = Vec::new();
    for target in targets {
        let info = info_path(&root, target);
        let key = parse_info(&read(&info)?)
            .link_key
            .ok_or_else(|| Error::Refused(format!("{} has no key", info.display())))?;
        keys.push((target, key));
    }
    change(paths, service, Action::Restore, &keys)
}

/// Removes the old key of one device from a backup, and the backup when it is empty.
pub fn delete(id: &str, device: Mac) -> Result<()> {
    delete_in(&Paths::default(), id, device)
}

pub fn delete_in(paths: &Paths, id: &str, device: Mac) -> Result<()> {
    let _lock = lock(paths)?;
    let (root, targets) = saved_in(paths, id, Some(device))?;
    targets
        .into_iter()
        .try_for_each(|target| remove(&root, target))
}

/// Keeps the newest `keep` old keys of every device and removes the others.
pub fn prune(keep: usize) -> Result<()> {
    prune_in(&Paths::default(), keep)
}

pub fn prune_in(paths: &Paths, keep: usize) -> Result<()> {
    let _lock = lock(paths)?;
    let mut kept = BTreeMap::<Target, usize>::new();
    for backup in list_backups_in(paths)? {
        for Saved { target, .. } in backup.devices {
            let count = kept.entry(target).or_default();
            *count += 1;
            if *count > keep.max(1) {
                remove(&paths.own.join("backups").join(&backup.id), target)?;
            }
        }
    }
    Ok(())
}

/// Only an id and devices from the list are used, so they can't lead to another folder.
fn saved_in(paths: &Paths, id: &str, only: Option<Mac>) -> Result<(PathBuf, Vec<Target>)> {
    let backup = list_backups_in(paths)?
        .into_iter()
        .find(|backup| backup.id == id)
        .ok_or_else(|| Error::Refused(format!("there is no backup called {id}")))?;
    let targets: Vec<Target> = backup
        .devices
        .iter()
        .map(|saved| saved.target)
        .filter(|target| only.is_none_or(|device| target.device == device))
        .collect();
    if targets.is_empty() {
        return Err(Error::Refused(format!(
            "backup {id} has no key for this device"
        )));
    }
    Ok((paths.own.join("backups").join(&backup.id), targets))
}

/// Never removes a folder that still has something in it.
fn remove(backup: &Path, target: Target) -> Result<()> {
    let info = info_path(backup, target);
    fs::remove_file(&info).map_err(|e| Error::io(info.display(), e))?;
    let device = info.parent().unwrap_or(backup);
    let adapter = device.parent().unwrap_or(backup);
    if fs::remove_dir(device).is_ok()
        && fs::remove_dir(adapter).is_ok()
        && bluez::addresses_in(backup)?.is_empty()
    {
        let _ = fs::remove_file(backup.join(Action::FILE));
        let _ = fs::remove_dir(backup);
    }
    Ok(())
}

/// All backups, newest first.
pub fn list_backups() -> Result<Vec<Backup>> {
    list_backups_in(&Paths::default())
}

pub fn list_backups_in(paths: &Paths) -> Result<Vec<Backup>> {
    let root = paths.own.join("backups");
    let entries = match fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(Error::io(root.display(), e)),
    };
    let mut backups = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(root.display(), e))?;
        let Ok(id) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(made) = NaiveDateTime::parse_from_str(&id, ID_FORMAT) else {
            continue;
        };
        let mut devices = Vec::new();
        for (adapter, path) in bluez::addresses_in(&entry.path())? {
            for (device, path) in bluez::addresses_in(&path)? {
                // A power cut can leave a backup without its file. It must not hide the others.
                let Ok(info) = read(&path.join("info")) else {
                    continue;
                };
                let pairing = parse_info(&info);
                devices.push(Saved {
                    target: Target { adapter, device },
                    name: pairing.name,
                    kind: pairing.kind,
                });
            }
        }
        devices.sort_by_key(|saved| saved.target);
        backups.push(Backup {
            id,
            before: Action::read(&entry.path()),
            made: made.and_utc(),
            devices,
        });
    }
    backups.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(backups)
}

/// Writes `keys` to BlueZ. Bluetooth runs again afterwards if it ran before, whether
/// or not the change worked.
pub fn change(
    paths: &Paths,
    service: &mut dyn Service,
    action: Action,
    keys: &[(Target, Secret)],
) -> Result<Changed> {
    let _lock = lock(paths)?;
    let was_active = service.is_active()?;
    let result = change_stopped(paths, service, action, keys);
    let started = if was_active { service.start() } else { Ok(()) };
    let changed = result?;
    started?;
    Ok(changed)
}

/// Held until the file is closed.
fn lock(paths: &Paths) -> Result<File> {
    private_dir(&paths.own)?;
    let path = paths.own.join("lock");
    let lock = File::create(&path).map_err(|e| Error::io(path.display(), e))?;
    lock.try_lock()
        .map_err(|_| Error::Refused("another change is still running".into()))?;
    Ok(lock)
}

fn change_stopped(
    paths: &Paths,
    service: &mut dyn Service,
    action: Action,
    keys: &[(Target, Secret)],
) -> Result<Changed> {
    service.stop()?;

    // Read only now: BlueZ may write these files while it shuts down.
    let mut files = Vec::new();
    for (target, key) in keys {
        let path = info_path(&paths.bluez, *target);
        let old = read(&path)?;
        let new = with_link_key(&old, key)
            .ok_or_else(|| Error::Refused(format!("{} has no link key", path.display())))?;
        files.push((*target, path, old, new));
    }
    let (id, backup) = new_backup(&paths.own.join("backups"))?;
    write(&backup.join(Action::FILE), action.word())?;
    for (target, _, old, _) in &files {
        let copy = info_path(&backup, *target);
        private_dir(copy.parent().expect("info is always in a device folder"))?;
        write(&copy, old)?;
    }

    let written = files
        .iter()
        .try_for_each(|(_, path, _, new)| write(path, new))
        .and_then(|()| settle(service, &files));
    if let Err(cause) = written {
        let failed: Vec<String> = files
            .iter()
            .filter_map(|(_, path, old, _)| write(path, old).err())
            .map(|e| e.to_string())
            .collect();
        let rollback = if failed.is_empty() {
            "The old keys are back in place".to_owned()
        } else {
            format!(
                "Putting the old keys back failed too ({}). They are saved in {}",
                failed.join("; "),
                backup.display()
            )
        };
        return Err(Error::RolledBack {
            cause: Box::new(cause),
            rollback,
        });
    }
    for ((target, key), (_, _, old, _)) in keys.iter().zip(&files) {
        // Only the sync at startup reads this. The keys are in place, so a problem here
        // must not look like a failed change.
        let _ = match action {
            Action::Sync | Action::Startup => remember(paths, *target, key),
            // What a restore replaces is the Windows key, unless an earlier one is known.
            Action::Restore if remembered(paths, *target).is_none() => parse_info(old)
                .link_key
                .map_or(Ok(()), |key| remember(paths, *target, &key)),
            Action::Restore => Ok(()),
        };
    }
    Ok(Changed {
        backup: id,
        devices: keys.iter().map(|(target, _)| *target).collect(),
    })
}

/// The Windows key this program last put into Linux. If Windows still has the same one,
/// a different key in Linux is there on purpose.
pub(crate) fn remembered(paths: &Paths, target: Target) -> Option<Secret> {
    Secret::from_hex(&fs::read_to_string(memory_path(paths, target)).ok()?)
}

pub(crate) fn remember(paths: &Paths, target: Target, key: &Secret) -> Result<()> {
    let path = memory_path(paths, target);
    private_dir(path.parent().unwrap_or(&paths.own))?;
    write(&path, &key.to_hex())
}

fn memory_path(paths: &Paths, target: Target) -> PathBuf {
    paths
        .own
        .join("copied")
        .join(target.adapter.to_string())
        .join(target.device.to_string())
}

/// Any program that talks to Bluetooth can make D-Bus start the service again in the
/// middle of a change. It would then have loaded the old keys and could write them
/// back, so stop it again and check.
fn settle(service: &mut dyn Service, files: &[(Target, PathBuf, String, String)]) -> Result<()> {
    for _ in 0..5 {
        if !service.is_active()? {
            return Ok(());
        }
        service.stop()?;
        for (_, path, _, new) in files {
            if read(path)? != *new {
                write(path, new)?;
            }
        }
    }
    Err(Error::Refused(
        "another program keeps starting Bluetooth".into(),
    ))
}

/// Makes a folder that did not exist before, so no backup ever replaces another.
fn new_backup(root: &Path) -> Result<(String, PathBuf)> {
    private_dir(root)?;
    loop {
        let id = Utc::now().format(ID_FORMAT).to_string();
        let path = root.join(&id);
        match DirBuilder::new().mode(0o700).create(&path) {
            Ok(()) => return Ok((id, path)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            Err(e) => return Err(Error::io(path.display(), e)),
        }
    }
}

fn info_path(root: &Path, target: Target) -> PathBuf {
    root.join(target.adapter.to_string())
        .join(target.device.to_string())
        .join("info")
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| Error::io(path.display(), e))
}

pub(crate) fn private_dir(path: &Path) -> Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|e| Error::io(path.display(), e))
}

/// Replaces the file in one step, so a power cut leaves either the old or the new one.
pub(crate) fn write(path: &Path, content: &str) -> Result<()> {
    let temporary = path.with_extension("bluezdualpair");
    let replace = || {
        let _ = fs::remove_file(&temporary);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        File::open(path.parent().unwrap_or(Path::new("/")))?.sync_all()
    };
    replace().map_err(|e| {
        let _ = fs::remove_file(&temporary);
        Error::io(path.display(), e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hive::{Adapters, Pairing};
    use std::time::{Duration, UNIX_EPOCH};

    const ADAPTER: &str = "0A:0B:0C:0D:0E:0F";

    fn mac(text: &str) -> Mac {
        Mac::parse(text).unwrap()
    }

    fn system(devices: &[(&str, u8, u64)]) -> Adapters {
        let devices = devices
            .iter()
            .map(|(address, key, seconds)| {
                let pairing = Pairing {
                    link_key: Secret::from_bytes(&[*key; 16]),
                    time: Some(UNIX_EPOCH + Duration::from_secs(*seconds)),
                    ..Pairing::default()
                };
                (mac(address), pairing)
            })
            .collect::<BTreeMap<_, _>>();
        Adapters::from([(mac(ADAPTER), devices)])
    }

    #[test]
    fn only_devices_that_gain_from_it_are_chosen() {
        const SAME: &str = "11:11:11:11:11:11";
        const DIFFER: &str = "22:22:22:22:22:22";
        const OUTDATED: &str = "33:33:33:33:33:33";
        const WINDOWS: &str = "44:44:44:44:44:44";
        let windows = system(&[
            (SAME, 1, 50),
            (DIFFER, 1, 50),
            (OUTDATED, 1, 50),
            (WINDOWS, 1, 50),
        ]);
        let linux = system(&[(SAME, 1, 10), (DIFFER, 2, 10), (OUTDATED, 2, 90)]);
        let chosen = |only: &[&str], force| {
            let only: Vec<Mac> = only.iter().map(|text| mac(text)).collect();
            choose(&windows, &linux, &only, force).map(|keys| {
                keys.iter()
                    .map(|(target, _)| target.device.to_string())
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(chosen(&[], false).unwrap(), [DIFFER]);
        assert_eq!(chosen(&[], true).unwrap(), [DIFFER, OUTDATED]);
        assert_eq!(chosen(&[OUTDATED], true).unwrap(), [OUTDATED]);
        assert!(chosen(&[SAME], false).unwrap().is_empty());
        for refused in [OUTDATED, WINDOWS, "55:55:55:55:55:55"] {
            assert!(
                matches!(chosen(&[refused], false), Err(Error::Refused(_))),
                "{refused}"
            );
            assert!(chosen(&[DIFFER, refused], false).is_err(), "all or nothing");
        }
    }
}
