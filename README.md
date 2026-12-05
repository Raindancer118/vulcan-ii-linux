<div align="center">

# Vulcan II for Linux

**Everything Swarm II does for the ROCCAT Vulcan II, running natively on Linux.**<br>
No Windows, no Wine, no cloud account. Profiles, remapping, macros and lighting, straight over USB.

[![CI](https://github.com/Raindancer118/vulcan-ii-linux/actions/workflows/ci.yml/badge.svg)](https://github.com/Raindancer118/vulcan-ii-linux/actions/workflows/ci.yml) [![Release](https://img.shields.io/github/v/release/Raindancer118/vulcan-ii-linux?color=e6e8eb&labelColor=16171a)](https://github.com/Raindancer118/vulcan-ii-linux/releases) [![License: MIT](https://img.shields.io/badge/license-MIT-e6e8eb?labelColor=16171a)](LICENSE) ![Linux](https://img.shields.io/badge/Linux-GTK4%20%C2%B7%20Rust-e6e8eb?labelColor=16171a)

<img src="docs/img/preview.gif" alt="Live lighting preview: Colorwave running across the keyboard" width="720">

<sub>The live preview mirrors the effect, speed, brightness and colors you set, while you set them.</sub>

</div>

---

> **Unofficial.** Not made by, affiliated with or endorsed by ROCCAT or Turtle Beach. The protocol was reverse-engineered for interoperability. Use at your own risk; it never touches the firmware.

## Why this exists

The Vulcan II stores everything on the keyboard itself, but the only way to change it was Swarm II on Windows. OpenRGB can drive the LEDs, and that is where Linux support stopped. Remapping, macros, Easy Shift, the FN layer and the five on-board profiles were out of reach.

This project closes that gap. It covers what Swarm II does for this keyboard, plus a few things Swarm never had.

## Features

| | Swarm II | Vulcan II for Linux |
|---|:---:|:---:|
| 5 on-board profiles, switch, rename | ✓ | ✓ |
| Remapping in Game Mode, FN layer, Easy Shift, M-keys | ✓ | ✓ |
| Hotkeys (`Ctrl+Shift+T` on a single key) | ✓ | ✓ |
| Macros with delays and repeat count | ✓ | ✓ |
| Built-in functions: profiles, brightness, media, browser, power, Win lock | ✓ | ✓ |
| PC functions: open app, website, folder, lock screen, mute mic | ✓ | ✓ via `vulcan2d` (beta) |
| All 9 effects, brightness, speed | ✓ | ✓ |
| Full-spectrum colors: static, gradient, per key | ✓ | ✓ |
| Switch profile automatically per application | ✓ | ✓ Hyprland (beta) |
| On-screen notification when you switch with FN | ✓ | ✓ (beta) |
| Import your setup from Swarm | | ✓ |
| Read the whole profile back from the keyboard and diff it | | ✓ |
| Command line for scripts and keybindings | | ✓ |
| Profiles as plain JSON you can version | | ✓ |
| Firmware update | ✓ | not yet |

## Screenshots

<p align="center">
<img src="docs/img/assign.png" alt="Remapping in Game Mode" width="49%">
<img src="docs/img/gradient.png" alt="Gradient colors with the full color picker" width="49%">
</p>

The layout follows Swarm II in widescreen: icon rail, keyboard in the middle, functions and effects on the right. It is fully resizable and stacks the panels on narrow windows. The interface is in German for now.

## Install

You need Rust, GTK 4.12+ and libadwaita 1.4+.

```sh
# Arch / CachyOS
sudo pacman -S --needed rust gtk4 libadwaita
# Debian / Ubuntu
sudo apt install cargo libgtk-4-dev libadwaita-1-dev libudev-dev

git clone https://github.com/Raindancer118/vulcan-ii-linux && cd vulcan-ii-linux
cargo build --release
packaging/install.sh

# once, so your user may talk to the keyboard
sudo cp packaging/70-vulcan2.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger
```

`install.sh` puts `vulcan2-gtk`, `vulcan2` and `vulcan2d` into `~/.local/bin`, adds a launcher and enables the background service. Prebuilt binaries are attached to every [release](https://github.com/Raindancer118/vulcan-ii-linux/releases).

No keyboard at hand? `vulcan2-gtk --demo` opens the interface without one and saves nothing.

## Command line

Everything in the GUI is scriptable.

```sh
vulcan2 info                                   # firmware, layout, active profile
vulcan2 profile 2                              # switch to profile 2
vulcan2 effect ripple --speed 4 --brightness 50
vulcan2 key q f13                              # Game Mode: Q sends F13
vulcan2 key f9 volume-up --layer fn            # FN+F9 turns the volume up
vulcan2 key a strg+shift+t --layer easyshift   # Easy Shift+A reopens a tab
vulcan2 macro s "gg wp" --repeat 2             # Easy Shift+S types it twice
vulcan2 key f10 open-website --layer fn && vulcan2 target f10 https://github.com
vulcan2 autoswitch add steam_app_730 3 && vulcan2 autoswitch on
vulcan2 read && vulcan2 diff                   # keyboard and saved profiles in sync?
vulcan2 show '#101018' w=#ff3030 a=#ff3030 s=#ff3030 d=#ff3030   # live, not saved
vulcan2 functions                              # every assignable function
```

## The background service

The keyboard runs most functions on its own. A few, such as "open application" or "lock screen", it only announces to the PC, and Swarm executes them on Windows. On Linux that is `vulcan2d`, a small systemd user service that:

- runs those PC functions with whatever your desktop provides (KDE, GNOME, Hyprland),
- shows a notification when you change profile, brightness or effect with FN,
- switches profiles when a matching window gets focus.

Settings live in `~/.local/share/vulcan2/daemon.json` and are editable from the GUI. The service is new: the event channel is decoded from Swarm, but has seen little real-world testing yet. Reports are welcome.

## How it works

The protocol was rebuilt from three sources:

1. **USB captures** of Swarm II running in a Windows VM with the keyboard passed through. Every click was paired with the bytes it sent.
2. **Swarm's own profile file**, which holds the raw reports for all five profiles.
3. **The decompiled device module** (Ghidra), for the parts no capture shows: color modes, hotkey encoding, the event channel. Decompiling for interoperability is permitted under Art. 6 of EU Directive 2009/24/EC. No Turtle Beach code or artwork ships in this repository.

The result is documented in [`docs/PROTOKOLL.md`](docs/PROTOKOLL.md) (German). Every report the tool writes is checked byte for byte against what Swarm sends, and most of them against the keyboard by writing and reading back.

## Swarm artwork (optional)

The effect tiles look exactly like Swarm's if you have Swarm's images. They belong to Turtle Beach, so they are not included. If you have the installer:

```sh
7z x "Turtle Beach Swarm II Installer Setup_*.exe" -oswarm
python3 tools/extract_assets.py "swarm/Turtle Beach Swarm II.exe"
```

Without them the tiles are plain, as in the screenshots above.

## Hardware

| Device | USB ID | Status |
|---|---|---|
| ROCCAT Vulcan II | `1e7d:2f4e` | tested, firmware 1.09, ISO/DE |
| Vulcan II Max, Mini, TKL, Turtle Beach Vulcan II | various | not supported yet |

The siblings share most of the protocol. If you own one and want to help, a short USB capture of Swarm is all it takes, [open an issue](https://github.com/Raindancer118/vulcan-ii-linux/issues).

## Safety

- Firmware is never written. Firmware updates are not implemented yet.
- The keyboard's base layer is read-only by design; only Game Mode, FN, Easy Shift, macros and lighting change.
- `vulcan2 read` takes a full copy of all profiles. Keep one before you experiment, and `vulcan2 write` puts it back.

## Credits

Lighting builds on the groundwork in [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB). Everything else was reverse-engineered for this project.

MIT licensed.
