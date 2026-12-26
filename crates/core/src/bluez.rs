//! Reads the pairings BlueZ keeps in `/var/lib/bluetooth`.

use crate::hive::{Adapters, Kind, Pairing};
use crate::{Error, Mac, Result, Secret};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub const STATE_DIR: &str = "/var/lib/bluetooth";

pub fn read_pairings(state_dir: &Path) -> Result<Adapters> {
    let mut adapters = Adapters::new();
    for (adapter, path) in addresses_in(state_dir)? {
        let devices = adapters.entry(adapter).or_default();
        for (device, path) in addresses_in(&path)? {
            let info = path.join("info");
            let content = match fs::read(&info) {
                Ok(content) => content,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(Error::io(info.display(), e)),
            };
            let mut pairing = parse_info(&String::from_utf8_lossy(&content));
            // BlueZ also keeps files for devices it has seen but not paired.
            if pairing.link_key.is_some() || pairing.low_energy {
                // BlueZ rewrites the file often, but makes the folder only when pairing.
                pairing.time = fs::metadata(&path).and_then(|m| m.created()).ok();
                devices.insert(device, pairing);
            }
        }
    }
    Ok(adapters)
}

/// Replaces the link key in the text of an `info` file and keeps everything else.
/// `None` if the file has no link key.
pub(crate) fn with_link_key(content: &str, key: &Secret) -> Option<String> {
    let mut out = String::with_capacity(content.len());
    let (mut in_section, mut replaced) = (false, false);
    for line in content.split_inclusive('\n') {
        let text = line.trim();
        if text.starts_with('[') {
            in_section = text == "[LinkKey]";
        }
        if in_section && !replaced && text.starts_with("Key=") {
            out.push_str("Key=");
            out.push_str(&key.to_hex());
            out.push('\n');
            replaced = true;
        } else {
            out.push_str(line);
        }
    }
    replaced.then_some(out)
}

pub(crate) fn addresses_in(dir: &Path) -> Result<Vec<(Mac, std::path::PathBuf)>> {
    let wrap = |e| Error::io(dir.display(), e);
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).map_err(wrap)? {
        let entry = entry.map_err(wrap)?;
        if let Some(mac) = entry.file_name().to_str().and_then(Mac::parse) {
            found.push((mac, entry.path()));
        }
    }
    Ok(found)
}

pub(crate) fn parse_info(content: &str) -> Pairing {
    let mut pairing = Pairing::default();
    let mut section = "";
    for line in content.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
            // Older BlueZ versions write SlaveLongTermKey for PeripheralLongTermKey.
            pairing.low_energy |= name.ends_with("LongTermKey");
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match (section, key) {
            ("General", "Name") if !value.is_empty() => pairing.name = Some(value.to_owned()),
            ("General", "Class") => {
                let class = value.strip_prefix("0x").unwrap_or(value);
                pairing.kind = u32::from_str_radix(class, 16).map_or(Kind::Other, Kind::from_class);
            }
            ("LinkKey", "Key") => pairing.link_key = Secret::from_hex(value),
            _ => {}
        }
    }
    pairing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_info() {
        let pairing = parse_info(
            "[General]\nName=Space Travel 2\nClass=0x240404\n\n[LinkKey]\nKey=000102030405060708090A0B0C0D0E0F\nType=4\nPINLength=0\n",
        );
        assert_eq!(pairing.name.as_deref(), Some("Space Travel 2"));
        assert_eq!(pairing.kind, Kind::Headphones);
        assert_eq!(
            pairing.link_key,
            Secret::from_bytes(&(0..16).collect::<Vec<u8>>())
        );
        assert!(!pairing.low_energy);
    }

    #[test]
    fn only_the_link_key_changes() {
        let info = |key| {
            format!(
                "[General]\nName=A\nKey=x\n\n[LongTermKey]\nKey=y\n\n[LinkKey]\nKey={key}\nType=4\n"
            )
        };
        let key = Secret::from_bytes(&[0xAB; 16]).unwrap();
        assert_eq!(
            with_link_key(&info("00"), &key),
            Some(info(&"AB".repeat(16)))
        );
        assert_eq!(with_link_key("[General]\nName=A\n", &key), None);
    }

    #[test]
    fn low_energy_info() {
        let pairing = parse_info(
            "[General]\nName=Mouse\n[PeripheralLongTermKey]\nKey=000102030405060708090A0B0C0D0E0F\n",
        );
        assert!(pairing.low_energy);
        assert_eq!(pairing.link_key, None);
    }
}
