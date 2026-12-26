//! Reads hives made for the test. No real pairing is used here.

use bluezdualpair_core::hive::{self, Adapters, Kind};
use bluezdualpair_core::windows::{HiveFiles, Volume};
use bluezdualpair_core::{Error, Mac, Secret};
use regf::marvin32_hash;
use regf::transaction_log::{DirtyPageReference, LogEntry};
use regf::writer::HiveBuilder;
use std::fs;
use std::path::Path;
use std::process::Command;

const BINS: usize = 4096;
const PARAMETERS: &str = r"Services\BTHPORT\Parameters";

fn mac(text: &str) -> Mac {
    Mac::parse(text).unwrap()
}

/// Control set 2 is in use. Control set 1 holds an outdated key, as it does after
/// Windows switched sets.
fn hive(link_key: [u8; 16]) -> Vec<u8> {
    let mut hive = HiveBuilder::new_with_name("ROOT").unwrap();
    hive.create_key("Select").unwrap();
    hive.add_value_dword("Select", Some("Current"), 2).unwrap();
    for (set, key) in [("ControlSet001", [0xEE; 16]), ("ControlSet002", link_key)] {
        let adapter = format!(r"{set}\{PARAMETERS}\Keys\0a0b0c0d0e0f");
        hive.create_key(&adapter).unwrap();
        hive.add_value_binary(&adapter, Some("112233445566"), &key)
            .unwrap();
        hive.add_value_binary(&adapter, Some("MasterIRK"), &[9; 16])
            .unwrap();
        let le = format!(r"{adapter}\aabbccddeeff");
        hive.create_key(&le).unwrap();
        hive.add_value_binary(&le, Some("LTK"), &[7; 16]).unwrap();
        let device = format!(r"{set}\{PARAMETERS}\Devices\112233445566");
        hive.create_key(&device).unwrap();
        hive.add_value_binary(&device, Some("Name"), b"Test headset\0")
            .unwrap();
        hive.add_value_dword(&device, Some("COD"), 0x240404)
            .unwrap();
    }
    root_first(hive.to_bytes().unwrap())
}

/// Windows always stores the root key in the first cell and notatin relies on it.
/// `regf` puts a security descriptor there, which these tests don't need.
fn root_first(mut hive: Vec<u8>) -> Vec<u8> {
    const FIRST: usize = 0x20;
    let u32_at = |at: usize| u32::from_le_bytes(hive[at..at + 4].try_into().unwrap());
    let cell_size = |at: usize| (u32_at(at) as i32).unsigned_abs() as usize;
    let root = BINS + u32_at(36) as usize;
    let (first, room) = (BINS + FIRST, cell_size(BINS + FIRST));
    let length = cell_size(root);
    assert!(length <= room);
    hive.copy_within(root + 4..root + length, first + 4);
    hive[36..40].copy_from_slice(&(FIRST as u32).to_le_bytes());
    seal(&mut hive);
    hive
}

/// Updates the checksum of the hive header.
fn seal(hive: &mut [u8]) {
    let words = hive[..508].as_chunks::<4>().0;
    let checksum = words
        .iter()
        .fold(0, |sum, word| sum ^ u32::from_le_bytes(*word));
    hive[508..512].copy_from_slice(&checksum.to_le_bytes());
}

fn check(adapters: &Adapters, link_key: [u8; 16]) {
    let devices = &adapters[&mac("0a0b0c0d0e0f")];
    assert_eq!(devices.len(), 2, "MasterIRK is not a device");
    let headset = &devices[&mac("112233445566")];
    assert_eq!(headset.link_key, Secret::from_bytes(&link_key));
    assert_eq!(headset.name.as_deref(), Some("Test headset"));
    assert_eq!(headset.kind, Kind::Headphones);
    assert!(!headset.low_energy);
    let mouse = &devices[&mac("aabbccddeeff")];
    assert!(mouse.low_energy);
    assert_eq!(mouse.link_key, None);
}

/// Marks the hive as not fully written and returns a log that holds what is missing.
fn make_dirty(old: &mut [u8], new: &[u8]) -> Vec<u8> {
    assert_eq!(old.len(), new.len());
    old[4..8].copy_from_slice(&6u32.to_le_bytes());
    old[8..12].copy_from_slice(&5u32.to_le_bytes());
    seal(old);

    let bins = new[BINS..].to_vec();
    let entry = LogEntry {
        signature: *b"HvLE",
        size: (40 + 8 + bins.len()).next_multiple_of(512) as u32,
        flags: 0,
        sequence_number: 5,
        hive_bins_data_size: bins.len() as u32,
        dirty_pages_count: 1,
        hash1: 0,
        hash2: 0,
        page_references: vec![DirtyPageReference {
            offset: 0,
            size: bins.len() as u32,
        }],
        dirty_pages: vec![bins],
    };
    let mut bytes = Vec::new();
    entry.write(&mut bytes).unwrap();
    // regf 0.3.0 has the seed of these hashes in the wrong byte order, so Windows and
    // notatin would reject its entries.
    const SEED: u64 = 0x82EF_4D88_7A4E_55C5;
    let hash = marvin32_hash(&bytes[40..], SEED);
    bytes[24..32].copy_from_slice(&hash.to_le_bytes());
    let hash = marvin32_hash(&bytes[..32], SEED);
    bytes[32..40].copy_from_slice(&hash.to_le_bytes());

    [&old[..512], &bytes].concat()
}

#[test]
fn reads_the_control_set_in_use() {
    let files = HiveFiles {
        primary: hive([1; 16]),
        logs: vec![Vec::new(), Vec::new()],
    };
    check(&hive::read_pairings(files).unwrap(), [1; 16]);
}

#[test]
fn applies_changes_that_are_only_in_the_log() {
    let (mut primary, new) = (hive([1; 16]), hive([2; 16]));
    let log = make_dirty(&mut primary, &new);
    let stale = HiveFiles {
        primary: primary.clone(),
        logs: Vec::new(),
    };
    check(&hive::read_pairings(stale).unwrap(), [1; 16]);
    let files = HiveFiles {
        primary,
        logs: vec![log, Vec::new()],
    };
    check(&hive::read_pairings(files).unwrap(), [2; 16]);
}

#[test]
fn a_file_that_is_no_hive_is_an_error() {
    for primary in [Vec::new(), vec![0; 8192], b"regf".to_vec()] {
        let files = HiveFiles {
            primary,
            logs: Vec::new(),
        };
        assert!(matches!(hive::read_pairings(files), Err(Error::Hive(_))));
    }
}

/// Makes an NTFS image and fills it through a FUSE mount in a private namespace.
fn image(dir: &Path, hive: Option<&[u8]>, hiberfil: &[u8]) -> std::path::PathBuf {
    let image = dir.join("ntfs.img");
    fs::File::create(&image).unwrap().set_len(32 << 20).unwrap();
    let made = Command::new("mkntfs")
        .args(["-F", "-Q", "-q"])
        .arg(&image)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    fs::create_dir(dir.join("mnt")).unwrap();
    fs::write(dir.join("hiberfil"), hiberfil).unwrap();
    let mut script = String::from("set -e; ntfs-3g ntfs.img mnt; cp hiberfil mnt/hiberfil.sys;");
    if let Some(hive) = hive {
        fs::write(dir.join("hive"), hive).unwrap();
        script += "mkdir -p mnt/Windows/System32/config; cp hive mnt/Windows/System32/config/SYSTEM; : > mnt/Windows/System32/config/SYSTEM.LOG1;";
    }
    script += "umount mnt";
    let filled = Command::new("unshare")
        .args(["-rm", "sh", "-c", &script])
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(filled.status.success(), "{filled:?}");
    image
}

#[test]
#[ignore = "needs mkntfs, ntfs-3g and user namespaces"]
fn reads_a_partition_and_leaves_it_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let image = image(dir.path(), Some(&hive([3; 16])), b"HIBRrest");
    let before = fs::read(&image).unwrap();

    let mut volume = Volume::open(&image).unwrap();
    let files = volume.system_hive().unwrap();
    assert_eq!(files.logs.len(), 1);
    check(&hive::read_pairings(files).unwrap(), [3; 16]);
    assert!(volume.is_hibernated().unwrap());

    assert!(before == fs::read(&image).unwrap(), "the image changed");
}

#[test]
#[ignore = "needs mkntfs, ntfs-3g and user namespaces"]
fn a_data_partition_has_no_hive() {
    let dir = tempfile::tempdir().unwrap();
    let image = image(dir.path(), None, &[0; 8]);
    let mut volume = Volume::open(&image).unwrap();
    assert!(matches!(volume.system_hive(), Err(Error::NotFound(_))));
    assert!(!volume.is_hibernated().unwrap());
}
