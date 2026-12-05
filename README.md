# Vulcan II (inofficial Linux build)

Linux-Ersatz für Swarm II für die ROCCAT Vulcan II (USB `1e7d:2f4e`). Nicht von ROCCAT oder Turtle Beach.

Das Protokoll ist per USB-Mitschnitt von Swarm II rekonstruiert (`docs/PROTOKOLL.md`), die Beleuchtung baut auf der Vorarbeit von OpenRGB auf.

## Was geht

| | |
|---|---|
| Profile 1–5 wechseln, umbenennen, sichern, importieren | ja |
| Tastenbelegung Game Mode, FN-Ebene, Easy Shift | ja |
| Makros (Text tippen, auf Easy Shift oder FN) | ja |
| Effekte, Helligkeit, Tempo, Farben, Custom je Taste | ja |
| Belegungen aus Swarm II übernehmen (`RP_VULCAN_II_ISO.ini`) | ja |
| Farben live zeigen, ohne zu speichern (`vulcan2 show`) | ja |
| Firmware-Update | noch nicht |

Die normale Belegung (ohne Game Mode) ist in der Tastatur fest, wie bei Swarm.

## Installieren

Braucht Rust, GTK 4.12+ und libadwaita 1.4+.

```sh
cargo build --release
packaging/install.sh
sudo cp packaging/70-vulcan2.rules /etc/udev/rules.d/ && sudo udevadm control --reload && sudo udevadm trigger
```

Danach „Vulcan II (inofficial Linux build)“ im Startmenü oder `vulcan2-gtk`. Ohne Tastatur: `vulcan2-gtk --demo`.

## Kommandozeile

```sh
vulcan2 info
vulcan2 profile 2                       # Profil 2 aktivieren
vulcan2 effect ripple --speed 4
vulcan2 key q f13                       # Game Mode: Q wird F13
vulcan2 key a f16 --layer easyshift
vulcan2 macro s "gg wp" --layer easyshift
vulcan2 read && vulcan2 diff            # Speicher mit der Tastatur abgleichen
vulcan2 import-swarm RP_VULCAN_II_ISO.ini
```

Profile liegen in `~/.local/share/vulcan2/profiles.json`.

## Swarm-Grafiken (optional)

Mit Swarms Effektbildern sehen die Kacheln aus wie im Original. Die Bilder gehören Turtle Beach und sind nicht im Repo. Wer Swarm II hat, holt sie sich selbst:

```sh
7z x "Turtle Beach Swarm II Installer Setup_*.exe" -oswarm
python3 tools/extract_assets.py "swarm/Turtle Beach Swarm II.exe"
```

Lizenz: MIT
