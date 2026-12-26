//! Reads Bluetooth keys from an offline Windows installation and compares them
//! with the keys BlueZ holds. Nothing in this crate writes to the Windows side.

pub mod bluez;
pub mod change;
pub mod hive;
pub mod key;
pub mod partition;
pub mod scan;
pub mod windows;

pub use key::{Mac, Secret};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("{device}: can't read this NTFS partition: {source}")]
    Ntfs {
        device: String,
        source: ntfs::NtfsError,
    },
    #[error("{0} is not in this partition")]
    NotFound(String),
    #[error("{path} is {size} bytes, more than this program will read")]
    TooLarge { path: String, size: u64 },
    #[error("the Windows registry can't be read: {0}")]
    Hive(String),
    #[error("{0}")]
    Refused(String),
    #[error("systemctl {action} bluetooth.service failed: {detail}")]
    Service { action: String, detail: String },
    #[error("{cause}. {rollback}")]
    RolledBack { cause: Box<Error>, rollback: String },
}

impl Error {
    pub fn io(path: impl std::fmt::Display, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_string(),
            source,
        }
    }

    pub fn is_permission_denied(&self) -> bool {
        matches!(self, Self::Io { source, .. } if source.kind() == std::io::ErrorKind::PermissionDenied)
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
