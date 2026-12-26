# BluezDualPair

Use one Bluetooth pairing in both Windows and Linux on the same computer.

A Bluetooth device remembers one key per computer. Windows and Linux share the same
Bluetooth adapter but keep their own keys, so pairing in one system breaks the pairing
in the other. BluezDualPair copies the key from Windows to Linux, and the device then
connects in both.

## Status

Early. The command line tool works and has been tested with a Bluetooth Classic speaker on
one laptop. The desktop app is being built. Low Energy devices are listed but not synced yet.

## How to use it

Pair in this order. A device only accepts the key of its last pairing, so Windows has to
come last.

1. In Linux, pair the device.
2. Restart into Windows and pair it again there. If it is already in the list, remove it first.
3. Choose **Restart**, not Shut down, and start Linux. Don't pair the device again.
4. Sync:

```sh
sudo bluezdualpair scan    # shows which keys differ, changes nothing
sudo bluezdualpair sync    # copies the keys, Bluetooth restarts for a moment
```

To sync only one device, add its address: `sudo bluezdualpair sync 00:00:5E:00:53:0A`.

Every sync makes a backup first. `sudo bluezdualpair restore` lists the backups, and
`sudo bluezdualpair restore ID` puts one back.

## What it does to your system

- Windows is never changed. Its partition is opened read-only and is not mounted.
- In Linux, only the link key in `/var/lib/bluetooth/<adapter>/<device>/info` changes.
- If a step fails, the old file is put back.
- Backups contain the old keys. They are in `/var/lib/bluezdualpair/backups`, readable by root only.
- Keys are never printed.

## Limits

- An NTFS partition locked with BitLocker can't be read.
- If Windows is hibernated or shut down with Fast Startup, its newest keys may be missing.
- Only one Windows installation with Bluetooth pairings is supported.

## Build

Needs Rust 1.90 for the command line tool and 1.100 for the desktop app.

```sh
cargo build --release -p bluezdualpair        # target/release/bluezdualpair
cargo build --release -p bluezdualpair-gui    # target/release/bluezdualpair-gui
cargo test -- --include-ignored               # needs mkntfs and ntfs-3g
```

## License

MIT. The app also contains parts with their own licenses:

- Google Sans Flex, cut down and renamed, under the [SIL Open Font License](crates/gui/fonts/OFL.txt)
- Material Symbols by Google, under the [Apache License 2.0](crates/gui/icons/LICENSE)

This project is not affiliated with BlueZ or Microsoft.
