#!/bin/sh
# Installs what `cargo build --release` made, or removes it again:
#   sudo packaging/install.sh
#   sudo packaging/install.sh --remove
# Backups in /var/lib/bluezdualpair stay either way.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
built=$here/../target/release
policy=io.github.fforfachriza.bluezdualpair.policy

if [ "$(id -u)" -ne 0 ]; then
    echo "Run this with sudo." >&2
    exit 1
fi

if [ "${1:-}" = --remove ]; then
    systemctl disable --quiet bluezdualpair.service 2>/dev/null || true
    rm -f /usr/bin/bluezdualpair /usr/bin/bluezdualpair-gui \
        "/usr/share/polkit-1/actions/$policy" \
        /usr/share/applications/bluezdualpair.desktop \
        /usr/lib/systemd/system/bluezdualpair.service
    systemctl daemon-reload
    echo "Removed. Old keys are still in /var/lib/bluezdualpair/backups."
    exit 0
fi

for file in bluezdualpair bluezdualpair-gui; do
    if [ ! -x "$built/$file" ]; then
        echo "$file is not built yet. Run: cargo build --release" >&2
        exit 1
    fi
done

# The policy names /usr/bin/bluezdualpair, so the place is fixed.
install -Dm755 "$built/bluezdualpair" /usr/bin/bluezdualpair
install -Dm755 "$built/bluezdualpair-gui" /usr/bin/bluezdualpair-gui
install -Dm644 "$here/$policy" "/usr/share/polkit-1/actions/$policy"
install -Dm644 "$here/bluezdualpair.desktop" /usr/share/applications/bluezdualpair.desktop
# Only makes the service known. It stays off until you turn it on in Settings.
install -Dm644 "$here/bluezdualpair.service" /usr/lib/systemd/system/bluezdualpair.service
systemctl daemon-reload
echo "Installed. Open BluezDualPair from your app menu."
