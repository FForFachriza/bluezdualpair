# BluezDualPair design direction

Design read: a desktop utility for people who dual boot Linux and Windows, in a Material 3 Expressive style with a locksmith's eye. Dial: ENERGY 2 / RHYTHM 2 / MOTION 2.

- Product: copies Bluetooth keys from Windows to Linux, so a device paired in both stays connected in both.
- Character: careful, calm, a little playful.
- World: the key cutter. Two keys work together only when their teeth match.
- The screen's one job: find the device whose keys differ, and sync it.

## Decisions and reasons

- Colour: every role comes from the system theme (matugen or DankMaterialShell). Brass is only the fallback when no theme is found. Reason: the owner wants the app to belong to the desktop.
- Accent use: the Linux key and the main action. Reason: those are the two things that change when you sync.
- Focal point: two keys, Windows from the left and Linux from the right. Teeth that differ leave gaps. After a sync they close into one even seam.
- Motif: the tooth pattern, large in the detail view and small in each list row. It comes from a random per-device seed, never from the real key, so screenshots are safe.
- Type: Google Sans Flex only. Reason: it is made for Material 3 Expressive, and its tabular figures keep addresses aligned without a second font.
- Icons: Material Symbols Rounded. Reason: it has a real glyph for each device type and belongs to the same system as the components.
- Navigation: three words in the top bar, a bottom bar when narrow. Reason: three destinations do not need a sidebar next to a list.
- Radius: 28 panels, 16 groups, 12 controls, 4 between rows in a group. Only the main action is fully round, so it stands out.
- Shadows, glass, glow, gradients: none. Levels come from surface steps.
- Motion: only the key and the main action use springs. Everything else is a short colour change. Reduced motion swaps the key animation for a cross-fade.
- Logo: the product name as text, by the owner's choice for now.
- Languages: English and Indonesian.

## Notes for the build

- The pairing order page also opens from "Show pairing order". In that case its text leaves out "No device is paired in both systems yet".
- Syncing takes less than a second plus the time to type the password. So the syncing state is one heading with a loading indicator, not the drawn list of steps.
- "Choose a folder" is gone from "Windows not found". Every connected NTFS partition is searched already.
- "Sync at startup" is off by default. The drawn switch is on only to show both states. The row is missing when the service is not installed.
- The partition and the backup limit are picked in a dialog with rows. Deleting a backup asks first.
- Added in the build: a page for when the password was not given, and keys that are missing in Linux.
- Content stops growing at 1200 px and stays centred, so large screens don't pull it apart.
- Device names, addresses, dates and scan results in the design are samples, apart from Space Travel 2.
