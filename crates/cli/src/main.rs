use bluezdualpair_core::Mac;
use bluezdualpair_core::change::{self, Backup, Changed, Target};
use bluezdualpair_core::scan::{self, Reason, Report, Status};
use serde::Serialize;
use std::ffi::OsString;
use std::fmt::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const HELP: &str = "\
Use one Bluetooth pairing in both Windows and Linux on the same computer.

Usage: bluezdualpair <command> [--json]

  scan                   Show which paired devices have the same key in both
                         systems. Reads only.
  sync [ADDRESS]...      Copy keys from Windows to Linux, for all devices whose keys
                         differ or only for these. Bluetooth restarts.
      --force            Also copy a key that looks older than the Linux pairing.
  restore                List the backups. Every sync makes one.
  restore ID             Put the keys of a backup back. Bluetooth restarts.

      --json             Print the result as JSON.
  -h, --help             Show this help.
  -V, --version          Show the version.

All commands need root. Windows is never changed and keys are never printed.

Before the first sync, pair the device in Linux, then in Windows, then start Linux
again. A device only remembers the system it was paired with last.
";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("bluezdualpair: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    use lexopt::prelude::*;

    let (mut json, mut force) = (false, false);
    let mut words: Vec<OsString> = Vec::new();
    let mut args = lexopt::Parser::from_env();
    while let Some(arg) = args.next().map_err(|e| e.to_string())? {
        match arg {
            Short('h') | Long("help") => {
                print!("{HELP}");
                return Ok(());
            }
            Short('V') | Long("version") => {
                println!("bluezdualpair {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            Long("json") => json = true,
            Long("force") => force = true,
            Value(value) => words.push(value),
            other => return Err(other.unexpected().to_string()),
        }
    }
    let words: Vec<&str> = words
        .iter()
        .map(|word| word.to_str().ok_or("an argument is not valid text"))
        .collect::<Result<_, _>>()?;
    if force && words.first() != Some(&"sync") {
        return Err("--force only works with sync".into());
    }

    match words.as_slice() {
        [] => Err("no command given. Try 'bluezdualpair scan' or --help.".into()),
        ["scan"] => show(json, &scan::scan().map_err(explain)?, table),
        ["sync", devices @ ..] => {
            let devices: Vec<Mac> = devices
                .iter()
                .map(|text| Mac::parse(text).ok_or(format!("'{text}' is not a Bluetooth address")))
                .collect::<Result<_, _>>()?;
            finish_even_if_interrupted()?;
            let changed = change::apply(&devices, force).map_err(explain)?;
            show(json, &changed, |changed| match changed {
                Some(changed) => done(changed),
                None => "Nothing to sync. 'bluezdualpair scan' shows why.\n".into(),
            })
        }
        ["restore"] => show(json, &change::list_backups().map_err(explain)?, |list| {
            backups(list)
        }),
        ["restore", id] => {
            finish_even_if_interrupted()?;
            show(json, &change::restore(id).map_err(explain)?, done)
        }
        [command, ..] => Err(format!(
            "'{command}' is no command or has too many arguments. Try --help."
        )),
    }
}

/// Ctrl+C or a closed terminal in the middle of a change would leave Bluetooth off.
/// A change takes a few seconds, so these signals only set a flag nobody reads.
fn finish_even_if_interrupted() -> Result<(), String> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    for signal in [SIGHUP, SIGINT, SIGTERM] {
        signal_hook::flag::register(signal, Arc::new(AtomicBool::new(false)))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn explain(error: bluezdualpair_core::Error) -> String {
    if error.is_permission_denied() {
        format!("{error}. Run it with sudo.")
    } else {
        error.to_string()
    }
}

fn show<T: Serialize>(json: bool, value: &T, text: impl Fn(&T) -> String) -> Result<(), String> {
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(value).map_err(|e| e.to_string())?
        );
    } else {
        print!("{}", text(value));
    }
    Ok(())
}

fn done(changed: &Changed) -> String {
    let mut out = String::new();
    for Target { device, .. } in &changed.devices {
        let _ = writeln!(out, "New key written for {device}");
    }
    let _ = writeln!(
        out,
        "To undo: sudo bluezdualpair restore {}",
        changed.backup
    );
    out
}

fn backups(list: &[Backup]) -> String {
    if list.is_empty() {
        return "No backups yet.\n".into();
    }
    let mut out = String::new();
    for backup in list {
        let devices: Vec<_> = backup
            .devices
            .iter()
            .map(|t| t.device.to_string())
            .collect();
        let _ = writeln!(out, "{}  {}", backup.id, devices.join(", "));
    }
    out
}

fn table(report: &Report) -> String {
    let mut out = String::new();
    for windows in &report.windows {
        let _ = writeln!(
            out,
            "Windows on {} ({})",
            windows.device.display(),
            size(windows.size)
        );
        if windows.hibernated {
            let _ = writeln!(
                out,
                "  Windows is hibernated or uses Fast Startup. Its newest keys may be missing here.\n  Restart Windows once (Restart, not Shut down) and scan again."
            );
        }
        for adapter in &windows.adapters {
            let _ = writeln!(out, "\n  Adapter {}", adapter.address);
            if adapter.devices.is_empty() {
                let _ = writeln!(out, "    No paired devices");
            }
            for device in &adapter.devices {
                let _ = writeln!(
                    out,
                    "    {}  {:<28}  {}",
                    device.address,
                    printable(device.name.as_deref().unwrap_or("Unnamed device")),
                    describe(device.status)
                );
            }
        }
        if windows.adapters.is_empty() {
            let _ = writeln!(out, "  No Bluetooth pairings in either system");
        }
        out.push('\n');
    }
    if report.windows.is_empty() {
        let _ = writeln!(out, "No readable Windows installation found.");
    }
    for skipped in &report.unreadable {
        let reason = match &skipped.reason {
            Reason::Bitlocker => "encrypted with BitLocker, can't be read",
            Reason::Failed(detail) => detail,
        };
        let _ = writeln!(
            out,
            "Skipped {} ({}): {reason}",
            skipped.device.display(),
            size(skipped.size)
        );
    }
    out
}

fn describe(status: Status) -> &'static str {
    match status {
        Status::Match => "Keys match",
        Status::Differ => "Keys differ",
        Status::WindowsOutdated => "Keys differ, pair it in Windows again before syncing",
        Status::OnlyWindows => "Paired in Windows only",
        Status::OnlyLinux => "Paired in Linux only",
        Status::LowEnergy => "Bluetooth Low Energy, not supported yet",
    }
}

/// Device names come from other people's devices, so control characters that could
/// drive the terminal are dropped.
fn printable(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).collect()
}

fn size(bytes: u64) -> String {
    const GIB: u64 = 1 << 30;
    if bytes >= GIB {
        format!("{} GiB", bytes / GIB)
    } else {
        format!("{} MiB", bytes >> 20)
    }
}
