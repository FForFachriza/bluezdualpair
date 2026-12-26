# BluezDualPair

Use one Bluetooth pairing in both Windows and Linux on the same computer.

A Bluetooth device remembers one key per computer. Windows and Linux share the same
Bluetooth adapter but keep their own keys, so pairing in one system breaks the pairing
in the other. BluezDualPair copies the key from Windows to Linux, and the device then
connects in both.

![The list of devices, and two keys that differ](docs/devices-dark.png)

The devices in the pictures are made up.

## Status

Early. The command line tool has been tested with a Bluetooth Classic speaker on one laptop.
The desktop app is new. Low Energy devices are listed but not synced yet.

## How to use it

Pair in this order. A device only accepts the key of its last pairing, so Windows has to
come last.

1. In Linux, pair the device.
2. Restart into Windows and pair it again there. If it is already in the list, remove it first.
3. Choose **Restart**, not Shut down, and start Linux. Don't pair the device again.
4. Open BluezDualPair, choose the device, and choose **Sync from Windows**.

Every sync saves the old Linux key first. You can put it back from **Backups**.

### Sync at startup

Turn on **Sync at startup** in **Settings** and new Windows keys are copied before Bluetooth
starts. After pairing in Windows you then only choose Restart. It is off by default.

It is more careful than a sync by hand:

- It copies a Windows key only once. If you pair the device in Linux later, or restore an old
  key, it stays that way until Windows has a newer key.
- It changes nothing when Windows is hibernated or shut down with Fast Startup.
- If it fails, Bluetooth starts as usual. `journalctl -b -u bluezdualpair` shows what it did.

### Desktop

The app is in English and Indonesian. Its colours follow DankMaterialShell, and it uses its
own brass colours on other desktops. It needs a polkit agent, the program that shows the
password window. GNOME, KDE and most desktop shells have one.

### In a terminal

```sh
sudo bluezdualpair scan         # shows which keys differ, changes nothing
sudo bluezdualpair sync         # copies the keys, Bluetooth restarts for a moment
sudo bluezdualpair restore      # lists the backups
sudo bluezdualpair restore ID   # puts one back
sudo bluezdualpair startup on   # syncs new keys at every start, "off" stops it
```

To sync only one device, add its address: `sudo bluezdualpair sync 00:00:5E:00:53:0A`.
`bluezdualpair --help` shows the rest, such as deleting old backups and JSON output.

## What it does to your system

- Windows is never changed. Its partition is opened read-only and is not mounted.
- In Linux, only the link key in `/var/lib/bluetooth/<adapter>/<device>/info` changes.
- If a step fails, the old file is put back.
- Backups contain the old keys. They are in `/var/lib/bluezdualpair/backups`. The last key copied
  for each device is in `/var/lib/bluezdualpair/copied`. Only root can read these folders.
- Keys are never shown or printed. The teeth of the drawn keys come from the device address.
- The app runs as your user. Only the command line tool runs as root, after your password.

## Limits

- An NTFS partition locked with BitLocker can't be read.
- If Windows is hibernated or shut down with Fast Startup, its newest keys may be missing.
- With more than one Windows, choose one in **Settings**, or with `--windows` in a terminal.

## Build and install

There is no package yet. You need Rust 1.100 or newer, a C compiler, a Vulkan driver, and
the libraries `libxcb` and `libxkbcommon` with their X11 part.

```sh
cargo build --release
sudo packaging/install.sh            # to /usr/bin, with a menu entry
sudo packaging/install.sh --remove   # takes it away again, your backups stay
```

The command line tool alone needs only Rust 1.90: `cargo build --release -p bluezdualpair`.

To work on it:

```sh
cargo test -- --include-ignored      # needs mkntfs and ntfs-3g
DEMO=differ cargo run --profile quick -p bluezdualpair-gui --features demo   # made-up devices
```

## License

MIT. The app also contains parts with their own licenses:

- Google Sans Flex, cut down and renamed, under the [SIL Open Font License](crates/gui/fonts/OFL.txt)
- Material Symbols by Google, under the [Apache License 2.0](crates/gui/icons/LICENSE)

This project is not affiliated with BlueZ or Microsoft.
