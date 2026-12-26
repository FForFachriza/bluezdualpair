//! Picks the Bluetooth pairings out of an offline SYSTEM hive.

use crate::windows::HiveFiles;
use crate::{Error, Mac, Result, Secret};
use notatin::cell_key_node::CellKeyNode;
use notatin::cell_value::CellValue;
use notatin::parser::Parser;
use notatin::parser_builder::ParserBuilder;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Cursor;
use std::time::SystemTime;

#[derive(Debug, Default)]
pub struct Pairing {
    pub name: Option<String>,
    pub kind: Kind,
    /// Bluetooth Classic link key.
    pub link_key: Option<Secret>,
    /// The device also, or only, has Bluetooth Low Energy keys.
    pub low_energy: bool,
    /// Linux: when the device was paired. Windows: when any pairing of the adapter last
    /// changed, so this device was not paired later than that.
    pub time: Option<SystemTime>,
}

/// What a device says it is, from its Bluetooth "class of device" number.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Headphones,
    Speaker,
    Keyboard,
    Mouse,
    Gamepad,
    Phone,
    Computer,
    #[default]
    Other,
}

impl Kind {
    pub(crate) fn from_class(class: u32) -> Self {
        let (major, minor) = (class >> 8 & 0x1F, class >> 2 & 0x3F);
        match (major, minor) {
            (1, _) => Self::Computer,
            (2, _) => Self::Phone,
            (4, 1 | 2 | 6) => Self::Headphones,
            (4, 5 | 7 | 8 | 10) => Self::Speaker,
            // Peripherals: two bits for keyboard and mouse, then the finer kind.
            (5, _) if minor & 0x10 != 0 => Self::Keyboard,
            (5, _) if minor & 0x20 != 0 => Self::Mouse,
            (5, 1 | 2) => Self::Gamepad,
            _ => Self::Other,
        }
    }
}

/// Paired devices by adapter address.
pub type Adapters = BTreeMap<Mac, BTreeMap<Mac, Pairing>>;

pub fn read_pairings(files: HiveFiles) -> Result<Adapters> {
    let mut parser = open(files)?;
    let bluetooth = format!(
        r"ControlSet{:03}\Services\BTHPORT\Parameters",
        current_control_set(&mut parser)?
    );

    let mut adapters = Adapters::new();
    // A Windows that never had Bluetooth has no such key. That is an empty result.
    let Some(mut keys) = find(&mut parser, &format!(r"{bluetooth}\Keys"))? else {
        return Ok(adapters);
    };
    for mut adapter in keys.read_sub_keys(&mut parser) {
        let Some(address) = Mac::parse(&adapter.key_name) else {
            continue;
        };
        let time = Some(adapter.last_key_written_date_and_time().into());
        let devices = adapters.entry(address).or_default();
        for value in adapter.value_iter() {
            // Values such as MasterIRK and CentralIRK belong to the adapter itself.
            let Some(device) = Mac::parse(&value.get_pretty_name()) else {
                continue;
            };
            if let (CellValue::Binary(bytes), _) = value.get_content() {
                devices.entry(device).or_default().link_key = Secret::from_bytes(&bytes);
            }
        }
        for device in adapter.read_sub_keys(&mut parser) {
            if let Some(device) = Mac::parse(&device.key_name) {
                devices.entry(device).or_default().low_energy = true;
            }
        }
        devices.values_mut().for_each(|pairing| pairing.time = time);
    }

    if let Some(mut devices) = find(&mut parser, &format!(r"{bluetooth}\Devices"))? {
        for device in devices.read_sub_keys(&mut parser) {
            let Some(address) = Mac::parse(&device.key_name) else {
                continue;
            };
            let name = ["FriendlyName", "Name"]
                .iter()
                .find_map(|value| text(device.get_value(value)?.get_content().0));
            let kind = match device.get_value("COD").map(|value| value.get_content().0) {
                Some(CellValue::U32(class)) => Kind::from_class(class),
                _ => Kind::Other,
            };
            for paired in adapters.values_mut() {
                if let Some(pairing) = paired.get_mut(&address) {
                    pairing.name.clone_from(&name);
                    pairing.kind = kind;
                }
            }
        }
    }
    Ok(adapters)
}

fn open(files: HiveFiles) -> Result<Parser> {
    let mut builder = ParserBuilder::from_file(Cursor::new(files.primary));
    // Windows keeps LOG2 at zero bytes until it needs it.
    for log in files.logs.into_iter().filter(|log| !log.is_empty()) {
        builder.with_transaction_log(Cursor::new(log));
    }
    builder.build().map_err(|e| Error::Hive(e.to_string()))
}

fn find(parser: &mut Parser, path: &str) -> Result<Option<CellKeyNode>> {
    parser
        .get_key(path, false)
        .map_err(|e| Error::Hive(e.to_string()))
}

fn current_control_set(parser: &mut Parser) -> Result<u32> {
    let select = find(parser, "Select")?;
    match select.and_then(|key| Some(key.get_value("Current")?.get_content().0)) {
        Some(CellValue::U32(number)) => Ok(number),
        _ => Err(Error::Hive(
            "it doesn't say which control set is in use".into(),
        )),
    }
}

/// Windows stores device names as UTF-8 bytes that end with a zero.
fn text(value: CellValue) -> Option<String> {
    let text = match value {
        CellValue::Binary(bytes) => {
            let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
            String::from_utf8_lossy(&bytes[..end]).into_owned()
        }
        CellValue::String(text) => text,
        _ => return None,
    };
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::Kind;

    #[test]
    fn kinds_from_real_devices() {
        for (class, kind) in [
            (0x240404, Kind::Headphones),
            (0x240418, Kind::Headphones),
            (0x240414, Kind::Speaker),
            (0x002540, Kind::Keyboard),
            (0x002580, Kind::Mouse),
            (0x0025C0, Kind::Keyboard),
            (0x002508, Kind::Gamepad),
            (0x5A020C, Kind::Phone),
            (0, Kind::Other),
        ] {
            assert_eq!(Kind::from_class(class), kind, "{class:06X}");
        }
    }
}
