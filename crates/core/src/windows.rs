//! Reads files straight from an NTFS partition. The device is opened read-only and
//! never mounted, so neither this program nor the kernel's NTFS driver can change it.

use crate::{Error, Result};
use ntfs::indexes::NtfsFileNameIndex;
use ntfs::{Ntfs, NtfsError, NtfsFile, NtfsReadSeek};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

/// A SYSTEM hive is usually 10 to 30 MB. The limit keeps a damaged size field from
/// filling the memory.
const MAX_FILE: u64 = 512 * 1024 * 1024;
const HIVE: &str = r"Windows\System32\config\SYSTEM";

pub struct Volume {
    device: String,
    disk: BufReader<File>,
    ntfs: Ntfs,
}

pub struct HiveFiles {
    pub primary: Vec<u8>,
    pub logs: Vec<Vec<u8>>,
}

impl Volume {
    pub fn open(device: &Path) -> Result<Self> {
        let name = device.display().to_string();
        let file = File::open(device).map_err(|e| Error::io(&name, e))?;
        let mut disk = BufReader::with_capacity(64 * 1024, file);
        let wrap = |source| Error::Ntfs {
            device: name.clone(),
            source,
        };
        let mut ntfs = Ntfs::new(&mut disk).map_err(wrap)?;
        ntfs.read_upcase_table(&mut disk).map_err(wrap)?;
        Ok(Self {
            device: name,
            disk,
            ntfs,
        })
    }

    /// The registry hive that holds the Bluetooth keys, with its transaction logs.
    pub fn system_hive(&mut self) -> Result<HiveFiles> {
        let primary = self.read(HIVE, MAX_FILE)?;
        let mut logs = Vec::new();
        for suffix in ["LOG1", "LOG2"] {
            match self.read(&format!("{HIVE}.{suffix}"), MAX_FILE) {
                Ok(log) => logs.push(log),
                Err(Error::NotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(HiveFiles { primary, logs })
    }

    /// True after hibernation and after a normal shutdown with Fast Startup on. The
    /// newest registry changes may then only exist in the hibernation file.
    pub fn is_hibernated(&mut self) -> Result<bool> {
        match self.read_start("hiberfil.sys", 4) {
            Ok(head) => Ok(head.eq_ignore_ascii_case(b"hibr")),
            Err(Error::NotFound(_)) => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn read(&mut self, path: &str, limit: u64) -> Result<Vec<u8>> {
        self.read_with(path, |size| {
            if size > limit {
                return Err(Error::TooLarge {
                    path: path.to_owned(),
                    size,
                });
            }
            Ok(size as usize)
        })
    }

    fn read_start(&mut self, path: &str, count: u64) -> Result<Vec<u8>> {
        self.read_with(path, |size| Ok(size.min(count) as usize))
    }

    fn read_with(
        &mut self,
        path: &str,
        length: impl FnOnce(u64) -> Result<usize>,
    ) -> Result<Vec<u8>> {
        let device = &self.device;
        let wrap = |source: NtfsError| Error::Ntfs {
            device: device.clone(),
            source,
        };
        let missing = || Error::NotFound(path.to_owned());
        let disk = &mut self.disk;

        let mut file: NtfsFile = self.ntfs.root_directory(disk).map_err(wrap)?;
        for part in path.split('\\') {
            if !file.is_directory() {
                return Err(missing());
            }
            let index = file.directory_index(disk).map_err(wrap)?;
            let mut finder = index.finder();
            let entry = NtfsFileNameIndex::find(&mut finder, &self.ntfs, disk, part)
                .ok_or_else(missing)?
                .map_err(wrap)?;
            file = entry.to_file(&self.ntfs, disk).map_err(wrap)?;
        }

        let item = file.data(disk, "").ok_or_else(missing)?.map_err(wrap)?;
        let attribute = item.to_attribute().map_err(wrap)?;
        let mut value = attribute.value(disk).map_err(wrap)?;
        let mut content = vec![0; length(value.len())?];
        value.read_exact(disk, &mut content).map_err(wrap)?;
        Ok(content)
    }
}
