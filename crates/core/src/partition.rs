//! Finds partitions that could hold Windows, without mounting anything.

use crate::{Error, Result};
use serde::Serialize;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Ntfs,
    Bitlocker,
}

#[derive(Debug, Clone, Serialize)]
pub struct Partition {
    pub device: PathBuf,
    pub size: u64,
    pub kind: Kind,
    /// The number the partition got when it was formatted. Names like `sda2` can move to
    /// another partition when a drive is added, this can't.
    pub serial: u64,
}

/// Every NTFS or BitLocker partition in the machine.
pub fn list() -> Result<Vec<Partition>> {
    let class = Path::new("/sys/class/block");
    let mut found = Vec::new();
    for entry in fs::read_dir(class).map_err(|e| Error::io(class.display(), e))? {
        let entry = entry.map_err(|e| Error::io(class.display(), e))?;
        let is_partition = entry.path().join("partition").exists();
        // A BitLocker partition that was unlocked shows up as a second, readable device.
        let is_unlocked = fs::read_to_string(entry.path().join("dm/uuid"))
            .is_ok_and(|uuid| uuid.starts_with("CRYPT-BITLK-"));
        if !is_partition && !is_unlocked {
            continue;
        }
        let device = Path::new("/dev").join(entry.file_name());
        let (kind, serial) = match probe(&device) {
            Ok(Some(found)) => found,
            Ok(None) => continue,
            Err(e) if e.is_permission_denied() => return Err(e),
            // An empty card reader slot or a failing disk must not stop the search.
            Err(_) => continue,
        };
        let sectors = fs::read_to_string(entry.path().join("size")).unwrap_or_default();
        found.push(Partition {
            device,
            size: sectors.trim().parse::<u64>().unwrap_or(0) * 512,
            kind,
            serial,
        });
    }
    found.sort_by(|a, b| a.device.cmp(&b.device));
    Ok(found)
}

fn probe(device: &Path) -> Result<Option<(Kind, u64)>> {
    let mut head = [0; HEAD];
    File::open(device)
        .and_then(|mut f| f.read_exact(&mut head))
        .map_err(|e| Error::io(device.display(), e))?;
    Ok(kind_of(&head))
}

const HEAD: usize = 80;

fn kind_of(boot_sector: &[u8; HEAD]) -> Option<(Kind, u64)> {
    let kind = match &boot_sector[3..11] {
        b"NTFS    " => Kind::Ntfs,
        b"-FVE-FS-" => Kind::Bitlocker,
        _ => return None,
    };
    let serial = boot_sector[72..].try_into().map(u64::from_le_bytes).ok()?;
    Some((kind, serial))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_sector_tells_the_kind() {
        let head = |start: &[u8; 11]| {
            let mut head = [0; HEAD];
            head[..11].copy_from_slice(start);
            head[72] = 7;
            kind_of(&head)
        };
        assert_eq!(head(b"\xEB\x52\x90NTFS    "), Some((Kind::Ntfs, 7)));
        assert_eq!(head(b"\xEB\x58\x90-FVE-FS-"), Some((Kind::Bitlocker, 7)));
        assert_eq!(head(b"\xEB\x58\x90MSDOS5.0"), None);
    }
}
