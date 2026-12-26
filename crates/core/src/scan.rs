//! Compares the pairings of both systems. The result says whether keys match and
//! never contains a key.

use crate::hive::{self, Adapters, Pairing};
use crate::partition::{self, Kind, Partition};
use crate::windows::Volume;
use crate::{Error, Mac, Result, bluez};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
pub struct Report {
    pub windows: Vec<Windows>,
    /// Partitions that may hold Windows but could not be read.
    pub unreadable: Vec<Unreadable>,
}

#[derive(Debug, Serialize)]
pub struct Windows {
    pub device: PathBuf,
    pub size: u64,
    /// Windows was hibernated or shut down with Fast Startup, so its latest changes
    /// may be missing from the disk.
    pub hibernated: bool,
    pub adapters: Vec<Adapter>,
}

#[derive(Debug, Serialize)]
pub struct Unreadable {
    pub device: PathBuf,
    pub size: u64,
    pub reason: Reason,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "kebab-case", tag = "kind", content = "detail")]
pub enum Reason {
    Bitlocker,
    Failed(String),
}

#[derive(Debug, Serialize)]
pub struct Adapter {
    pub address: Mac,
    pub devices: Vec<Device>,
}

#[derive(Debug, Serialize)]
pub struct Device {
    pub address: Mac,
    pub name: Option<String>,
    pub status: Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Match,
    /// The key in Windows can be copied to Linux.
    Differ,
    /// The device was paired in Linux after the last pairing in Windows. It has already
    /// forgotten the Windows key, so copying that key would break it in Linux too.
    WindowsOutdated,
    OnlyWindows,
    OnlyLinux,
    /// Paired over Bluetooth Low Energy only, which can't be compared yet.
    LowEnergy,
}

/// A Windows installation with its keys. Stays inside this crate.
pub(crate) struct Found {
    pub partition: Partition,
    pub hibernated: bool,
    pub pairings: Adapters,
}

pub fn scan() -> Result<Report> {
    let linux = bluez::read_pairings(Path::new(bluez::STATE_DIR))?;
    let (found, unreadable) = find_windows()?;
    let windows = found
        .into_iter()
        .map(|found| Windows {
            adapters: compare(&found.pairings, &linux),
            hibernated: found.hibernated,
            device: found.partition.device,
            size: found.partition.size,
        })
        .collect();
    Ok(Report {
        windows,
        unreadable,
    })
}

pub(crate) fn find_windows() -> Result<(Vec<Found>, Vec<Unreadable>)> {
    let (mut found, mut unreadable) = (Vec::new(), Vec::new());
    for partition in partition::list()? {
        let reason = match partition.kind {
            Kind::Bitlocker => Reason::Bitlocker,
            Kind::Ntfs => match read_windows(&partition.device) {
                Ok((pairings, hibernated)) => {
                    found.push(Found {
                        partition,
                        hibernated,
                        pairings,
                    });
                    continue;
                }
                // An ordinary data partition.
                Err(Error::NotFound(_)) => continue,
                Err(e) => Reason::Failed(e.to_string()),
            },
        };
        unreadable.push(Unreadable {
            device: partition.device,
            size: partition.size,
            reason,
        });
    }
    Ok((found, unreadable))
}

fn read_windows(device: &Path) -> Result<(Adapters, bool)> {
    let mut volume = Volume::open(device)?;
    let pairings = hive::read_pairings(volume.system_hive()?)?;
    Ok((pairings, volume.is_hibernated()?))
}

pub fn compare(windows: &Adapters, linux: &Adapters) -> Vec<Adapter> {
    let adapters: BTreeSet<&Mac> = windows.keys().chain(linux.keys()).collect();
    adapters
        .into_iter()
        .map(|address| {
            let (in_windows, in_linux) = (windows.get(address), linux.get(address));
            let devices: BTreeSet<&Mac> = in_windows
                .into_iter()
                .chain(in_linux)
                .flat_map(|devices| devices.keys())
                .collect();
            Adapter {
                address: *address,
                devices: devices
                    .into_iter()
                    .map(|device| {
                        let w = in_windows.and_then(|d| d.get(device));
                        let l = in_linux.and_then(|d| d.get(device));
                        Device {
                            address: *device,
                            name: [l, w].into_iter().flatten().find_map(|p| p.name.clone()),
                            status: status(w, l),
                        }
                    })
                    .collect(),
            }
        })
        .collect()
}

pub(crate) fn status(windows: Option<&Pairing>, linux: Option<&Pairing>) -> Status {
    let key = |pairing: Option<&Pairing>| pairing.and_then(|p| p.link_key.clone());
    match (key(windows), key(linux)) {
        (Some(w), Some(l)) if w == l => Status::Match,
        (Some(_), Some(_)) => match (windows.and_then(|p| p.time), linux.and_then(|p| p.time)) {
            (Some(w), Some(l)) if l > w => Status::WindowsOutdated,
            _ => Status::Differ,
        },
        (Some(_), None) => Status::OnlyWindows,
        (None, Some(_)) => Status::OnlyLinux,
        (None, None) => Status::LowEnergy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Secret;
    use std::time::{Duration, UNIX_EPOCH};

    fn classic(byte: u8) -> Pairing {
        Pairing {
            link_key: Secret::from_bytes(&[byte; 16]),
            ..Pairing::default()
        }
    }

    #[test]
    fn every_status() {
        let le = Pairing {
            low_energy: true,
            ..Pairing::default()
        };
        assert_eq!(status(Some(&classic(1)), Some(&classic(1))), Status::Match);
        assert_eq!(status(Some(&classic(1)), Some(&classic(2))), Status::Differ);
        let at = |byte, seconds| Pairing {
            time: Some(UNIX_EPOCH + Duration::from_secs(seconds)),
            ..classic(byte)
        };
        assert_eq!(status(Some(&at(1, 20)), Some(&at(2, 10))), Status::Differ);
        assert_eq!(
            status(Some(&at(1, 10)), Some(&at(2, 20))),
            Status::WindowsOutdated
        );
        assert_eq!(status(Some(&at(1, 10)), Some(&at(1, 20))), Status::Match);
        assert_eq!(status(Some(&classic(1)), None), Status::OnlyWindows);
        assert_eq!(status(None, Some(&classic(1))), Status::OnlyLinux);
        assert_eq!(status(Some(&le), Some(&le)), Status::LowEnergy);
    }
}
