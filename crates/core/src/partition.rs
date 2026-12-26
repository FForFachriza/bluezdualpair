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
        let kind = match probe(&device) {
            Ok(Some(kind)) => kind,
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
        });
    }
    found.sort_by(|a, b| a.device.cmp(&b.device));
    Ok(found)
}

fn probe(device: &Path) -> Result<Option<Kind>> {
    let mut head = [0; 11];
    File::open(device)
        .and_then(|mut f| f.read_exact(&mut head))
        .map_err(|e| Error::io(device.display(), e))?;
    Ok(kind_of(&head))
}

fn kind_of(boot_sector: &[u8; 11]) -> Option<Kind> {
    match &boot_sector[3..] {
        b"NTFS    " => Some(Kind::Ntfs),
        b"-FVE-FS-" => Some(Kind::Bitlocker),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_sector_tells_the_kind() {
        assert_eq!(kind_of(b"\xEB\x52\x90NTFS    "), Some(Kind::Ntfs));
        assert_eq!(kind_of(b"\xEB\x58\x90-FVE-FS-"), Some(Kind::Bitlocker));
        assert_eq!(kind_of(b"\xEB\x58\x90MSDOS5.0"), None);
    }
}
