use bluezdualpair_core::change::{self, Action, Backup, Changed, Request, Target};
use bluezdualpair_core::reply::{Answer, Reply};
use bluezdualpair_core::scan::{self, Reason, Report, Status};
use bluezdualpair_core::{Error, Mac, startup};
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
      --windows NAME     Use the Windows on this partition, such as nvme0n1p3. Only
                         needed when there is more than one.
  restore                List the backups. Every sync and restore makes one.
  restore ID [ADDRESS]   Put the keys of a backup back, or only the key of one device.
                         Bluetooth restarts.
  delete ID ADDRESS      Remove the old key of one device from a backup.
  startup on             Copy new Windows keys every time the computer starts, before
                         Bluetooth runs. Off unless you turn it on.
      --windows NAME     The same as with sync.
  startup off            Stop doing that.
  startup run            What the service does. Not meant for the terminal.

      --keep NUMBER      With sync and restore: keep only this many backups of each
                         device and remove the older ones.

      --json             Print the result as JSON.
  -h, --help             Show this help.
  -V, --version          Show the version.

All commands need root. Windows is never changed and keys are never printed.

Before the first sync, pair the device in Linux, then in Windows, then start Linux
again. A device only remembers the system it was paired with last.
";

fn main() -> ExitCode {
    let (json, result) = match arguments() {
        Ok(Some((json, command))) => (json, run(json, command)),
        Ok(None) => return ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("bluezdualpair: {message}");
            return ExitCode::FAILURE;
        }
    };
    let Err(error) = result else {
        return ExitCode::SUCCESS;
    };
    if json {
        print_json(&Reply::Error((&error).into()));
    } else if error.is_permission_denied() {
        eprintln!("bluezdualpair: {error}. Run it with sudo.");
    } else {
        eprintln!("bluezdualpair: {error}");
    }
    ExitCode::FAILURE
}

enum Task {
    Scan,
    Sync(Request),
    Backups,
    Restore(String, Option<Mac>),
    Delete(String, Mac),
    Startup(Option<String>),
    NoStartup,
    RunStartup,
}

struct Command {
    task: Task,
    keep: Option<usize>,
}

/// `None` when there is nothing left to do.
fn arguments() -> Result<Option<(bool, Command)>, String> {
    use lexopt::prelude::*;

    let (mut json, mut force) = (false, false);
    let (mut windows, mut keep) = (None, None);
    let mut words: Vec<String> = Vec::new();
    let mut args = lexopt::Parser::from_env();
    let text = |value: std::ffi::OsString| {
        value
            .into_string()
            .map_err(|_| "an argument is not valid text".to_owned())
    };
    while let Some(arg) = args.next().map_err(|e| e.to_string())? {
        match arg {
            Short('h') | Long("help") => {
                print!("{HELP}");
                return Ok(None);
            }
            Short('V') | Long("version") => {
                println!("bluezdualpair {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            Long("json") => json = true,
            Long("force") => force = true,
            Long("windows") => windows = Some(text(args.value().map_err(|e| e.to_string())?)?),
            Long("keep") => {
                let number = args.value().and_then(|v| v.parse::<usize>());
                match number.map_err(|e| e.to_string())? {
                    0 => return Err("--keep needs at least 1".into()),
                    number => keep = Some(number),
                }
            }
            Value(value) => words.push(text(value)?),
            other => return Err(other.unexpected().to_string()),
        }
    }
    let address =
        |text: &&str| Mac::parse(text).ok_or(format!("'{text}' is not a Bluetooth address"));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if force && words.first() != Some(&"sync") {
        return Err("--force only works with sync".into());
    }
    if windows.is_some() && !matches!(words.as_slice(), ["sync", ..] | ["startup", "on"]) {
        return Err("--windows only works with sync and startup on".into());
    }
    if keep.is_some() && !matches!(words.as_slice(), ["sync", ..] | ["restore", _, ..]) {
        return Err("--keep only works with sync and restore".into());
    }
    let task = match words.as_slice() {
        [] => return Err("no command given. Try 'bluezdualpair scan' or --help.".into()),
        ["scan"] => Task::Scan,
        ["sync", devices @ ..] => Task::Sync(Request {
            only: devices.iter().map(address).collect::<Result<_, _>>()?,
            force,
            windows,
        }),
        ["restore"] => Task::Backups,
        ["restore", id] => Task::Restore((*id).to_owned(), None),
        ["restore", id, device] => Task::Restore((*id).to_owned(), Some(address(device)?)),
        ["delete", id, device] => Task::Delete((*id).to_owned(), address(device)?),
        ["startup", "on"] => Task::Startup(windows),
        ["startup", "off"] => Task::NoStartup,
        ["startup", "run"] => Task::RunStartup,
        [command, ..] => {
            return Err(format!(
                "'{command}' is no command or has the wrong arguments. Try --help."
            ));
        }
    };
    Ok(Some((json, Command { task, keep })))
}

fn run(json: bool, Command { task, keep }: Command) -> Result<(), Error> {
    if !matches!(task, Task::Scan | Task::Backups) {
        finish_even_if_interrupted()?;
    }
    let (changed, text) = match &task {
        Task::Scan if json => (None, String::new()),
        Task::Scan => (None, table(&scan::scan()?)),
        Task::Sync(request) => {
            let changed = change::apply(request)?;
            let text = match &changed {
                Some(changed) => done(changed, Action::Sync),
                None => "Nothing to sync. 'bluezdualpair scan' shows why.\n".into(),
            };
            (changed, text)
        }
        Task::Backups => (None, backups(&change::list_backups()?)),
        Task::Restore(id, only) => {
            let changed = change::restore(id, *only)?;
            let text = done(&changed, Action::Restore);
            (Some(changed), text)
        }
        Task::Delete(id, device) => {
            change::delete(id, *device)?;
            (None, format!("Removed the old key of {device}\n"))
        }
        Task::Startup(windows) => {
            startup::turn_on(windows.as_deref())?;
            let text = "New Windows keys are copied from the next start on\n";
            (None, text.into())
        }
        Task::NoStartup => {
            startup::turn_off()?;
            (None, "Keys are no longer copied at startup\n".into())
        }
        Task::RunStartup => match startup::run() {
            Ok(Some(changed)) => {
                let text = done(&changed, Action::Startup);
                (Some(changed), text)
            }
            Ok(None) => (None, "No new Windows keys\n".into()),
            // Nothing is broken when Windows can't be used today.
            Err(Error::Refused(reason)) => (None, format!("Nothing was changed: {reason}\n")),
            Err(error) => return Err(error),
        },
    };
    // The keys are already in place, so a problem here must not look like a failed sync.
    if let Some(Err(error)) = changed.as_ref().and(keep).map(change::prune) {
        eprintln!("bluezdualpair: could not remove old backups: {error}");
    }
    if json {
        print_json(&Reply::Ok(Answer {
            changed,
            report: scan::scan()?,
            backups: change::list_backups()?,
            startup: startup::is_on(),
        }));
    } else {
        print!("{text}");
    }
    Ok(())
}

fn print_json(reply: &Reply) {
    match serde_json::to_string(reply) {
        Ok(text) => println!("{text}"),
        Err(error) => eprintln!("bluezdualpair: {error}"),
    }
}

/// Ctrl+C or a closed terminal in the middle of a change would leave Bluetooth off.
/// A change takes a few seconds, so these signals only set a flag nobody reads.
fn finish_even_if_interrupted() -> Result<(), Error> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    for signal in [SIGHUP, SIGINT, SIGTERM] {
        signal_hook::flag::register(signal, Arc::new(AtomicBool::new(false)))
            .map_err(|e| Error::io("signal handler", e))?;
    }
    Ok(())
}

fn done(changed: &Changed, action: Action) -> String {
    let what = match action {
        Action::Sync | Action::Startup => "Copied the Windows key of",
        Action::Restore => "Put back the old key of",
    };
    let mut out = String::new();
    for Target { device, .. } in &changed.devices {
        let _ = writeln!(out, "{what} {device}");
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
            .map(|saved| saved.target.device.to_string())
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
    for skipped in &report.skipped {
        let reason = match &skipped.reason {
            Reason::Bitlocker => "encrypted with BitLocker, can't be read",
            Reason::Failed(detail) => detail,
            // Only worth a line when Windows is missing.
            Reason::NoWindows if report.windows.is_empty() => "no Windows on it",
            Reason::NoWindows => continue,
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
