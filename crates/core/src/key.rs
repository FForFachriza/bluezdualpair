use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use std::fmt;

/// A Bluetooth address.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Mac([u8; 6]);

impl Mac {
    /// Accepts `a4bfc6d0e5ff` (Windows) and `A4:BF:C6:D0:E5:FF` (BlueZ), nothing else.
    pub fn parse(text: &str) -> Option<Self> {
        let hex: Vec<u8> = match text.len() {
            12 => text.bytes().collect(),
            17 if text.bytes().skip(2).step_by(3).all(|b| b == b':') => text
                .bytes()
                .enumerate()
                .filter(|(i, _)| i % 3 != 2)
                .map(|(_, b)| b)
                .collect(),
            _ => return None,
        };
        decode_hex(&hex).map(Self)
    }
}

impl fmt::Display for Mac {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d, e, g] = self.0;
        write!(f, "{a:02X}:{b:02X}:{c:02X}:{d:02X}:{e:02X}:{g:02X}")
    }
}

impl fmt::Debug for Mac {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl Serialize for Mac {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Mac {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom("not a Bluetooth address"))
    }
}

/// A 128-bit Bluetooth key. It has no `Display` or `Serialize`, and `Debug` hides
/// the content, so a key can't end up in a log or in the JSON output by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret([u8; 16]);

impl Secret {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        bytes.try_into().ok().map(Self)
    }

    pub fn from_hex(text: &str) -> Option<Self> {
        decode_hex(text.trim().as_bytes()).map(Self)
    }

    /// The spelling BlueZ uses in its files. Only meant for writing those.
    pub(crate) fn to_hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02X}")).collect()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(hidden)")
    }
}

fn decode_hex<const N: usize>(hex: &[u8]) -> Option<[u8; N]> {
    if hex.len() != N * 2 {
        return None;
    }
    let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let mut out = [0; N];
    for (byte, pair) in out.iter_mut().zip(hex.as_chunks::<2>().0) {
        *byte = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_reads_both_spellings() {
        let mac = Mac::parse("a4bfc6d0e5ff").unwrap();
        assert_eq!(mac, Mac::parse("A4:BF:C6:D0:E5:FF").unwrap());
        assert_eq!(mac.to_string(), "A4:BF:C6:D0:E5:FF");
    }

    #[test]
    fn mac_rejects_everything_else() {
        for bad in [
            "",
            "cache",
            "a4bfc6d0e5f",
            "A4-BF-C6-D0-E5-FF",
            "../../../../etc",
            "A4:BF:C6:D0:E5:FG",
            "+4bfc6d0e5ff",
        ] {
            assert_eq!(Mac::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn secret_stays_hidden_in_debug_output() {
        let key = Secret::from_hex("00112233445566778899AABBCCDDEEFF").unwrap();
        assert_eq!(format!("{key:?}"), "Secret(hidden)");
    }
}
