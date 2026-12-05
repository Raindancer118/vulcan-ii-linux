# vulcan-ii-linux

Inoffizielles Linux-Werkzeug für die ROCCAT Vulcan II (USB `1e7d:2f4e`). Nicht von ROCCAT oder Turtle Beach.

Ziel ist der Funktionsumfang von Swarm II: Beleuchtung, Profile, Tastenbelegung, Makros, Easy-Shift. Das Protokoll wird per USB-Mitschnitt von Swarm II rekonstruiert, die Beleuchtung baut auf der Vorarbeit von OpenRGB auf.

## Stand

| | |
|---|---|
| Firmware und Layout lesen | geht |
| Direct-Mode (Farben live, nichts gespeichert) | geht |
| Gespeicherte Effekte, Profile, Tastenbelegung, Makros | in Arbeit |

## Benutzung

```sh
cargo build --release
sudo cp packaging/70-vulcan2.rules /etc/udev/rules.d/ && sudo udevadm control --reload && sudo udevadm trigger
./target/release/vulcan2 info
./target/release/vulcan2 show '#101018' w=#ff3030 a=#ff3030 s=#ff3030 d=#ff3030
./target/release/vulcan2 off
```

Lizenz: MIT
