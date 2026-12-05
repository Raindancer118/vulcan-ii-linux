#!/bin/sh
# Installiert vulcan2, vulcan2-gtk und den Dienst vulcan2d für den aktuellen Benutzer nach ~/.local (Release-Build nötig).
set -e
ROOT=$(cd "$(dirname "$0")/.." && pwd)
BIN="$HOME/.local/bin"
APPS="$HOME/.local/share/applications"
ICONS="$HOME/.local/share/icons/hicolor/scalable/apps"
mkdir -p "$BIN" "$APPS" "$ICONS"
for b in vulcan2 vulcan2-gtk vulcan2d; do
    [ -x "$ROOT/target/release/$b" ] || { echo "target/release/$b fehlt, erst 'cargo build --release'" >&2; exit 1; }
    install -m 755 "$ROOT/target/release/$b" "$BIN/$b"
done
install -m 644 "$ROOT/packaging/de.raindancer118.vulcan2.svg" "$ICONS/"
# Exec mit absolutem Pfad, damit der Starter auch ohne ~/.local/bin im PATH der Sitzung klappt
sed "s|^Exec=.*|Exec=$BIN/vulcan2-gtk|" "$ROOT/packaging/de.raindancer118.vulcan2.desktop" > "$APPS/de.raindancer118.vulcan2.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" || true
UNITS="$HOME/.config/systemd/user"
mkdir -p "$UNITS"
install -m 644 "$ROOT/packaging/vulcan2d.service" "$UNITS/"
if command -v systemctl >/dev/null; then
    systemctl --user daemon-reload && systemctl --user enable vulcan2d.service >/dev/null 2>&1 && systemctl --user restart vulcan2d.service || true
fi
echo "Installiert nach $BIN. udev-Regel (einmalig): sudo cp $ROOT/packaging/70-vulcan2.rules /etc/udev/rules.d/"
