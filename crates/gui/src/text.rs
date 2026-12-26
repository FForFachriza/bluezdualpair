//! Every sentence of the app, in both languages. `{name}`, `{disk}` and `{count}` are
//! filled in with [`fill`].

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "id")]
    Indonesian,
}

impl Language {
    pub fn of_the_system() -> Self {
        let value = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()));
        Self::from_locale(&value.unwrap_or_default())
    }

    fn from_locale(locale: &str) -> Self {
        match locale.split(['_', '.', '@']).next() {
            Some("id") => Self::Indonesian,
            _ => Self::English,
        }
    }

    pub fn text(self) -> &'static Text {
        match self {
            Self::English => &ENGLISH,
            Self::Indonesian => &INDONESIAN,
        }
    }
}

pub fn fill(sentence: &str, name: &str, value: &str) -> String {
    sentence.replace(&format!("{{{name}}}"), value)
}

pub struct Text {
    pub devices: &'static str,
    pub backups: &'static str,
    pub settings: &'static str,
    pub windows_on: &'static str,
    pub windows_missing: &'static str,
    pub scan_again: &'static str,
    pub back: &'static str,

    pub keys_differ: &'static str,
    pub keys_match: &'static str,
    pub only_linux: &'static str,
    pub only_windows: &'static str,
    pub low_energy: &'static str,
    pub needs_sync: &'static str,
    pub ready: &'static str,
    pub pair_in_windows: &'static str,
    pub pair_in_windows_again: &'static str,
    pub pair_in_linux: &'static str,
    pub not_supported: &'static str,
    pub copying: &'static str,
    pub sync_both: &'static str,
    pub sync_all: &'static str,
    pub unnamed: &'static str,
    pub this_device: &'static str,

    /// Headphones, speaker, keyboard, mouse, game controller, phone, computer, other.
    pub kinds: [&'static str; 8],
    pub no_windows_key: &'static str,
    pub no_linux_key: &'static str,

    pub differ_title: &'static str,
    pub differ_body: &'static str,
    pub sync: &'static str,
    pub sync_note: &'static str,
    pub cancelled: &'static str,
    pub recent_linux: &'static str,
    pub show_order: &'static str,
    pub match_title: &'static str,
    pub match_body: &'static str,
    pub match_backup: &'static str,
    pub restore_old: &'static str,
    pub outdated_title: &'static str,
    pub outdated_body: &'static str,
    pub only_linux_title: &'static str,
    pub only_linux_body: &'static str,
    pub only_windows_title: &'static str,
    pub only_windows_body: &'static str,
    pub low_energy_title: &'static str,
    pub low_energy_body: &'static str,
    pub syncing_title: &'static str,
    pub restoring_title: &'static str,
    pub working_body: &'static str,
    pub hibernated_title: &'static str,
    pub hibernated_body: &'static str,
    pub sync_anyway: &'static str,

    pub write_failed: &'static str,
    pub rolled_back: &'static str,
    pub service_failed: &'static str,
    pub service_body: &'static str,
    pub denied_title: &'static str,
    pub denied_body: &'static str,
    pub other_failed: &'static str,
    pub system_said: &'static str,
    pub try_again: &'static str,
    pub copy_details: &'static str,
    pub copied: &'static str,

    pub reading_title: &'static str,
    pub reading_body: &'static str,
    pub locked_title: &'static str,
    pub locked_body: &'static str,
    pub scan: &'static str,
    pub scan_failed: &'static str,

    pub order_title: &'static str,
    pub order_none: &'static str,
    pub order_body: &'static str,
    pub order_pair: &'static str,
    pub order_pair_note: &'static str,
    pub order_again: &'static str,
    pub order_again_note: &'static str,
    pub order_restart: &'static str,
    pub order_sync: &'static str,
    pub order_sync_note: &'static str,
    pub order_later: &'static str,

    pub missing_title: &'static str,
    pub missing_body: &'static str,
    pub missing_none: &'static str,
    pub locked_by_bitlocker: &'static str,
    pub no_windows_folder: &'static str,
    pub unreadable: &'static str,
    pub bitlocker_title: &'static str,
    pub bitlocker_body: &'static str,
    pub other_drive_title: &'static str,
    pub other_drive_body: &'static str,

    pub old_keys: &'static str,
    pub old_keys_body: &'static str,
    pub today: &'static str,
    pub yesterday: &'static str,
    pub months: [&'static str; 12],
    pub before_sync: &'static str,
    pub before_startup: &'static str,
    pub before_restore: &'static str,
    pub made_at: &'static str,
    pub restore: &'static str,
    pub delete: &'static str,
    pub delete_title: &'static str,
    pub delete_body: &'static str,
    pub cancel: &'static str,
    pub restored: &'static str,
    pub no_backups: &'static str,
    pub no_backups_body: &'static str,
    pub kept: &'static str,
    pub kept_all: &'static str,

    pub startup: &'static str,
    pub startup_body: &'static str,
    pub startup_failed: &'static str,
    pub partition: &'static str,
    pub partition_value: &'static str,
    pub partition_none: &'static str,
    pub partition_unknown: &'static str,
    pub change_partition: &'static str,
    pub partition_title: &'static str,
    pub limit: &'static str,
    pub limit_value: &'static str,
    pub limit_all: &'static str,
    pub change_limit: &'static str,
    pub limit_title: &'static str,
    pub limit_body: &'static str,
    pub limit_choice: &'static str,
    pub limit_choice_all: &'static str,
    pub language: &'static str,
    pub language_body: &'static str,
    pub colours: &'static str,
    pub colours_body: &'static str,
    pub colours_system: &'static str,
    pub colours_brass: &'static str,
}

static ENGLISH: Text = Text {
    devices: "Devices",
    backups: "Backups",
    settings: "Settings",
    windows_on: "Windows on {disk}",
    windows_missing: "Windows not found",
    scan_again: "Scan again",
    back: "Back to devices",

    keys_differ: "Keys differ",
    keys_match: "Keys match",
    only_linux: "Not paired in Windows",
    only_windows: "Not paired in Linux",
    low_energy: "Bluetooth Low Energy",
    needs_sync: "Needs a sync",
    ready: "Ready in both",
    pair_in_windows: "Pair it in Windows",
    pair_in_windows_again: "Pair it in Windows again",
    pair_in_linux: "Pair it in Linux first",
    not_supported: "Not supported yet",
    copying: "Copying the key",
    sync_both: "Sync both",
    sync_all: "Sync all",
    unnamed: "Unnamed device",
    this_device: "this device",

    kinds: [
        "Headphones",
        "Speaker",
        "Keyboard",
        "Mouse",
        "Game controller",
        "Phone",
        "Computer",
        "Device",
    ],
    no_windows_key: "No Windows key",
    no_linux_key: "No Linux key",

    differ_title: "The two keys are different",
    differ_body: "Linux can’t connect to this device until its key matches the one in Windows. Syncing copies the Windows key and backs up the old one.",
    sync: "Sync from Windows",
    sync_note: "Bluetooth restarts for a moment",
    cancelled: "Cancelled, nothing was changed",
    recent_linux: "Paired it in Linux most recently? Pair it in Windows again before you sync.",
    show_order: "Show pairing order",
    match_title: "Both keys match",
    match_body: "Turn on {name} and it should connect without pairing again.",
    match_backup: "The old Linux key is in Backups.",
    restore_old: "Restore old key",
    outdated_title: "The Windows key is out of date",
    outdated_body: "{name} was paired in Linux after Windows, so it has forgotten the Windows key. Restart into Windows and pair it there again. Then come back here, scan again, and sync it.",
    only_linux_title: "Windows has no key for this device",
    only_linux_body: "Restart into Windows and pair {name} there. Then come back here, scan again, and sync it.",
    only_windows_title: "Linux has no key for this device",
    only_windows_body: "Pair {name} in Linux first. Then restart into Windows and pair it there again, so the Windows key is the newest one. After that you can sync it here.",
    low_energy_title: "This device uses Bluetooth Low Energy",
    low_energy_body: "Its keys work differently, and BluezDualPair can’t copy them yet.",
    syncing_title: "Copying the Windows key",
    restoring_title: "Putting the old key back",
    working_body: "Enter your password if a window asks for it. Keep the computer on. This device stays disconnected until Bluetooth is back.",
    hibernated_title: "Windows is hibernated, so its keys may be out of date",
    hibernated_body: "Start Windows, hold Shift, and click Shut down. That saves the newest keys to the disk. You can also turn off Fast Startup in Windows to stop this from happening again.",
    sync_anyway: "Sync with these keys",

    write_failed: "Couldn’t write the new key",
    rolled_back: "BluezDualPair put the old key back.",
    service_failed: "Couldn’t restart Bluetooth",
    service_body: "Turning Bluetooth off and on may help.",
    denied_title: "Linux didn’t give permission",
    denied_body: "Changing Bluetooth keys needs an administrator password. If no window asked for it, your desktop has no polkit agent running.",
    other_failed: "That didn’t work",
    system_said: "The system reported:",
    try_again: "Try again",
    copy_details: "Copy error details",
    copied: "Copied",

    reading_title: "Reading keys from Windows",
    reading_body: "Enter your password if a window asks for it. Windows is opened read-only, so nothing on that side changes.",
    locked_title: "BluezDualPair needs your password",
    locked_body: "Only an administrator can read Bluetooth keys. Scanning changes nothing in Windows or Linux.",
    scan: "Scan for devices",
    scan_failed: "Couldn’t read the keys",

    order_title: "Pair in Linux first, then in Windows",
    order_none: "No device is paired in both systems yet.",
    order_body: "A Bluetooth device only remembers its last pairing, so Windows has to come last. Its key is the one Linux will copy.",
    order_pair: "Pair",
    order_pair_note: "the first time",
    order_again: "Pair again",
    order_again_note: "this one counts",
    order_restart: "Restart",
    order_sync: "Sync",
    order_sync_note: "from Windows",
    order_later: "After the first sync, new pairings only need to happen in Windows",

    missing_title: "Windows wasn’t found on this computer",
    missing_body: "BluezDualPair looks for the Windows folder on every NTFS partition. These are the ones it checked.",
    missing_none: "BluezDualPair looks for the Windows folder on every NTFS partition, and this computer has none.",
    locked_by_bitlocker: "Locked by BitLocker",
    no_windows_folder: "No Windows folder",
    unreadable: "Can’t be read",
    bitlocker_title: "If Windows uses BitLocker",
    bitlocker_body: "BluezDualPair can’t read a locked partition. Unlock it from your file manager, then scan again.",
    other_drive_title: "If Windows is on another drive",
    other_drive_body: "Connect the drive, then scan again.",

    old_keys: "Old Linux keys",
    old_keys_body: "BluezDualPair saves the current Linux key before it changes anything. Only root can read these files.",
    today: "Today",
    yesterday: "Yesterday",
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    before_sync: "Before a sync, {time}",
    before_startup: "Before a sync at startup, {time}",
    before_restore: "Before a restore, {time}",
    made_at: "Saved at {time}",
    restore: "Restore",
    delete: "Delete backup",
    delete_title: "Delete this old key?",
    delete_body: "The key of {name} saved at {time} will be gone for good. The key Linux uses now stays as it is.",
    cancel: "Cancel",
    restored: "Linux uses the old key of {name} again",
    no_backups: "No backups yet",
    no_backups_body: "The first sync saves the old Linux key here.",
    kept: "The {count} newest backups per device are kept. Change this in Settings.",
    kept_all: "Every backup is kept. Change this in Settings.",

    startup: "Sync at startup",
    startup_body: "Copies new Windows keys before Bluetooth starts, so devices connect as soon as you log in. It skips devices you paired in Linux later, and does nothing while Windows is hibernated.",
    startup_failed: "Couldn’t change the setting",
    partition: "Windows partition",
    partition_value: "{disk}, opened read-only",
    partition_none: "Not found",
    partition_unknown: "Not scanned yet",
    change_partition: "Change partition",
    partition_title: "Which Windows should be used?",
    limit: "Backups to keep",
    limit_value: "The newest {count} for each device",
    limit_all: "All of them",
    change_limit: "Change limit",
    limit_title: "How many backups should be kept?",
    limit_body: "Older ones are removed after the next sync or restore.",
    limit_choice: "The newest {count}",
    limit_choice_all: "All of them",
    language: "Language",
    language_body: "Used everywhere in the app",
    colours: "Colours",
    colours_body: "Follow your system theme, light and dark included",
    colours_system: "Read from DankMaterialShell",
    colours_brass: "No system theme found, using brass",
};

static INDONESIAN: Text = Text {
    devices: "Perangkat",
    backups: "Cadangan",
    settings: "Setelan",
    windows_on: "Windows di {disk}",
    windows_missing: "Windows tidak ditemukan",
    scan_again: "Pindai lagi",
    back: "Kembali ke perangkat",

    keys_differ: "Kunci berbeda",
    keys_match: "Kunci cocok",
    only_linux: "Belum di-pair di Windows",
    only_windows: "Belum di-pair di Linux",
    low_energy: "Bluetooth Low Energy",
    needs_sync: "Perlu disinkronkan",
    ready: "Siap di keduanya",
    pair_in_windows: "Pair di Windows dulu",
    pair_in_windows_again: "Pair ulang di Windows",
    pair_in_linux: "Pair di Linux dulu",
    not_supported: "Belum didukung",
    copying: "Menyalin kunci",
    sync_both: "Sinkronkan dua-duanya",
    sync_all: "Sinkronkan semua",
    unnamed: "Perangkat tanpa nama",
    this_device: "perangkat ini",

    kinds: [
        "Headphone",
        "Speaker",
        "Keyboard",
        "Mouse",
        "Pengendali game",
        "Ponsel",
        "Komputer",
        "Perangkat",
    ],
    no_windows_key: "Tidak ada kunci Windows",
    no_linux_key: "Tidak ada kunci Linux",

    differ_title: "Kedua kunci ini berbeda",
    differ_body: "Linux belum bisa tersambung ke perangkat ini sampai kuncinya sama dengan Windows. Sinkronisasi menyalin kunci Windows dan mencadangkan kunci lama.",
    sync: "Sinkronkan dari Windows",
    sync_note: "Bluetooth dimulai ulang sebentar",
    cancelled: "Dibatalkan, tidak ada yang berubah",
    recent_linux: "Terakhir di-pair di Linux? Pair ulang di Windows dulu sebelum sinkronisasi.",
    show_order: "Lihat urutan pairing",
    match_title: "Kedua kunci sudah cocok",
    match_body: "Nyalakan {name}, dan perangkat ini seharusnya tersambung tanpa pair ulang.",
    match_backup: "Kunci Linux yang lama ada di Cadangan.",
    restore_old: "Pulihkan kunci lama",
    outdated_title: "Kunci Windows sudah usang",
    outdated_body: "{name} di-pair di Linux setelah Windows, jadi perangkat ini sudah melupakan kunci Windows. Masuk ke Windows dan pair ulang di sana. Lalu kembali ke sini, pindai lagi, dan sinkronkan.",
    only_linux_title: "Windows belum punya kunci perangkat ini",
    only_linux_body: "Masuk ke Windows dan pair {name} di sana. Lalu kembali ke sini, pindai lagi, dan sinkronkan.",
    only_windows_title: "Linux belum punya kunci perangkat ini",
    only_windows_body: "Pair {name} di Linux dulu. Lalu masuk ke Windows dan pair ulang di sana, supaya kunci Windows menjadi yang terbaru. Setelah itu kamu bisa menyinkronkannya di sini.",
    low_energy_title: "Perangkat ini memakai Bluetooth Low Energy",
    low_energy_body: "Cara kerja kuncinya berbeda, dan BluezDualPair belum bisa menyalinnya.",
    syncing_title: "Menyalin kunci Windows",
    restoring_title: "Mengembalikan kunci lama",
    working_body: "Masukkan kata sandi kalau ada jendela yang memintanya. Jangan matikan komputer. Perangkat ini terputus sampai Bluetooth menyala lagi.",
    hibernated_title: "Windows sedang hibernasi, jadi kuncinya mungkin usang",
    hibernated_body: "Nyalakan Windows, tahan Shift, lalu klik Shut down. Dengan begitu kunci terbaru tersimpan ke disk. Kamu juga bisa mematikan Fast Startup di Windows supaya ini tidak terulang.",
    sync_anyway: "Sinkronkan dengan kunci ini",

    write_failed: "Kunci baru gagal ditulis",
    rolled_back: "BluezDualPair sudah mengembalikan kunci lama.",
    service_failed: "Bluetooth gagal dimulai ulang",
    service_body: "Coba matikan lalu nyalakan lagi Bluetooth.",
    denied_title: "Linux tidak memberi izin",
    denied_body: "Mengubah kunci Bluetooth butuh kata sandi administrator. Kalau tidak ada jendela yang memintanya, berarti agen polkit di desktop ini tidak berjalan.",
    other_failed: "Itu tidak berhasil",
    system_said: "Pesan dari sistem:",
    try_again: "Coba lagi",
    copy_details: "Salin detail error",
    copied: "Tersalin",

    reading_title: "Membaca kunci dari Windows",
    reading_body: "Masukkan kata sandi kalau ada jendela yang memintanya. Windows dibuka hanya untuk dibaca, jadi tidak ada yang berubah di sana.",
    locked_title: "BluezDualPair butuh kata sandimu",
    locked_body: "Hanya administrator yang bisa membaca kunci Bluetooth. Memindai tidak mengubah apa pun di Windows maupun Linux.",
    scan: "Pindai perangkat",
    scan_failed: "Kunci gagal dibaca",

    order_title: "Pair di Linux dulu, baru di Windows",
    order_none: "Belum ada perangkat yang di-pair di kedua sistem.",
    order_body: "Perangkat Bluetooth hanya mengingat pairing terakhirnya, jadi Windows harus terakhir. Kunci dari Windows itulah yang disalin Linux.",
    order_pair: "Pair",
    order_pair_note: "pertama kali",
    order_again: "Pair ulang",
    order_again_note: "yang ini dipakai",
    order_restart: "Restart",
    order_sync: "Sinkronkan",
    order_sync_note: "dari Windows",
    order_later: "Setelah sinkronisasi pertama, pairing baru cukup dilakukan di Windows",

    missing_title: "Windows tidak ditemukan di komputer ini",
    missing_body: "BluezDualPair mencari folder Windows di setiap partisi NTFS. Ini partisi yang sudah diperiksa.",
    missing_none: "BluezDualPair mencari folder Windows di setiap partisi NTFS, dan komputer ini tidak punya satu pun.",
    locked_by_bitlocker: "Dikunci BitLocker",
    no_windows_folder: "Tidak ada folder Windows",
    unreadable: "Tidak bisa dibaca",
    bitlocker_title: "Kalau Windows memakai BitLocker",
    bitlocker_body: "BluezDualPair tidak bisa membaca partisi yang terkunci. Buka kuncinya dari pengelola file, lalu pindai lagi.",
    other_drive_title: "Kalau Windows ada di drive lain",
    other_drive_body: "Sambungkan drive itu, lalu pindai lagi.",

    old_keys: "Kunci Linux lama",
    old_keys_body: "BluezDualPair menyimpan kunci Linux yang sekarang sebelum mengubah apa pun. Hanya root yang bisa membaca file ini.",
    today: "Hari ini",
    yesterday: "Kemarin",
    months: [
        "Januari",
        "Februari",
        "Maret",
        "April",
        "Mei",
        "Juni",
        "Juli",
        "Agustus",
        "September",
        "Oktober",
        "November",
        "Desember",
    ],
    before_sync: "Sebelum sinkronisasi, {time}",
    before_startup: "Sebelum sinkronisasi saat startup, {time}",
    before_restore: "Sebelum pemulihan, {time}",
    made_at: "Disimpan pukul {time}",
    restore: "Pulihkan",
    delete: "Hapus cadangan",
    delete_title: "Hapus kunci lama ini?",
    delete_body: "Kunci {name} yang disimpan pukul {time} akan hilang selamanya. Kunci yang sekarang dipakai Linux tidak berubah.",
    cancel: "Batal",
    restored: "Linux memakai lagi kunci lama {name}",
    no_backups: "Belum ada cadangan",
    no_backups_body: "Sinkronisasi pertama menyimpan kunci Linux yang lama di sini.",
    kept: "{count} cadangan terbaru per perangkat disimpan. Ubah di Setelan.",
    kept_all: "Semua cadangan disimpan. Ubah di Setelan.",

    startup: "Sinkronkan saat startup",
    startup_body: "Menyalin kunci Windows yang baru sebelum Bluetooth menyala, jadi perangkat langsung tersambung saat kamu login. Perangkat yang belakangan di-pair di Linux dilewati, dan tidak ada yang disalin selama Windows hibernasi.",
    startup_failed: "Setelan gagal diubah",
    partition: "Partisi Windows",
    partition_value: "{disk}, dibuka hanya untuk dibaca",
    partition_none: "Tidak ditemukan",
    partition_unknown: "Belum dipindai",
    change_partition: "Ganti partisi",
    partition_title: "Windows mana yang dipakai?",
    limit: "Jumlah cadangan",
    limit_value: "{count} terbaru untuk tiap perangkat",
    limit_all: "Semuanya",
    change_limit: "Ubah batas",
    limit_title: "Berapa cadangan yang disimpan?",
    limit_body: "Yang lebih lama dihapus setelah sinkronisasi atau pemulihan berikutnya.",
    limit_choice: "{count} terbaru",
    limit_choice_all: "Semuanya",
    language: "Bahasa",
    language_body: "Dipakai di seluruh aplikasi",
    colours: "Warna",
    colours_body: "Mengikuti tema sistem, termasuk mode terang dan gelap",
    colours_system: "Dibaca dari DankMaterialShell",
    colours_brass: "Tema sistem tidak ditemukan, memakai kuningan",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_follows_the_locale() {
        for (locale, language) in [
            ("id_ID.UTF-8", Language::Indonesian),
            ("id", Language::Indonesian),
            ("en_US.UTF-8", Language::English),
            ("C", Language::English),
            ("", Language::English),
        ] {
            assert_eq!(Language::from_locale(locale), language, "{locale}");
        }
    }

    #[test]
    fn both_languages_use_the_same_blanks() {
        // Read from this file, so a new sentence is covered without a list to keep.
        let source = include_str!("text.rs");
        let blanks = |start: &str| {
            let part = &source[source.find(start).unwrap()..];
            let part = &part[..part.find("\n};").unwrap()];
            part.lines()
                .filter_map(|line| {
                    let (field, text) = line.trim().split_once(": \"")?;
                    let mut found: Vec<String> = text
                        .split('{')
                        .skip(1)
                        .filter_map(|rest| Some(rest.split_once('}')?.0.to_owned()))
                        .collect();
                    found.sort();
                    Some((field.to_owned(), found))
                })
                .collect::<Vec<_>>()
        };
        let english = blanks("static ENGLISH");
        assert!(english.len() > 100);
        assert_eq!(english, blanks("static INDONESIAN"));
    }
}
