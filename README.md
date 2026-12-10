# VXE Control

Lightweight cross-platform desktop application and CLI for monitoring and configuring the **VXE Dragonfly R1 SE Plus** mouse on **Windows** and **Linux (Fedora)**, built with **Rust + Tauri v2 + Vanilla HTML/CSS/JS** (no Node.js required).

## Supported Hardware

| Mode | VID | PID | Notes |
| :--- | :--- | :--- | :--- |
| Wired (USB-C) | `0x3554` | `0xF58F` | Pending end-to-end hardware verification |
| Wireless 2.4GHz (Stock) | `0x3554` | `0xF58E` | Standard CompX 2.4GHz dongle ID |
| Wireless 2.4GHz (1K Dongle) | `0x373B` | `0x1085` | Verified on real hardware (`UsagePage 0xFF02`, `Usage 0x0002`) |

## Features

- **System Tray & Battery Monitoring**
  - Displays connection mode (Wired / 2.4GHz / Sleeping / Disconnected), battery percentage, voltage (`mV`), and charging state.
  - Background polling every 3 seconds with automatic Wired ↔ 2.4GHz switching.
  - Preserves cached battery/config while the mouse is sleeping in 2.4GHz mode and re-syncs automatically on wake.
  - Closing the window minimizes the app to the system tray.
- **DPI & LED Stages**
  - Configure 1–8 active DPI stages (`50–18,000` DPI in `50` DPI steps), active stage selection, and per-stage RGB LED colors.
- **Performance & Sensor Settings**
  - Polling Rate (`125 / 250 / 500 / 1000 Hz`)
  - Lift-Off Distance (`1 mm / 2 mm`)
  - Click Debounce Time (`1–30 ms`)
  - Motion Sync, Angle Snapping, Ripple Control, and High Performance Mode
- **Power & App Settings**
  - Wireless auto-sleep timeout (`10–1800 s` in 10-second steps)
  - Autostart minimized (`--minimized`) via Windows Registry or Linux XDG autostart (`~/.config/autostart/vxe-control.desktop`)
  - Customizable background color/image and window/panel opacity
- **Safe EEPROM Writes**
  - Writes only changed fields (`0x00..=0xBC` safe config range) using CompX `0x55` checksums and verifies every write with a read-back check.

## Workspace Structure

```text
vxe-control/
├── Cargo.toml                  # Rust workspace root
├── crates/
│   ├── vxe-protocol/           # CompX 17-byte packet codec, checksums, EEPROM config model
│   ├── vxe-hid/                # hidapi transport, auto-switch, sleep/wake caching, verified writes
│   └── vxe-cli/                # Safe HID probe & configuration CLI
├── src-tauri/                  # Tauri v2 backend, system tray, polling loop, commands
├── ui/                         # Vanilla HTML/CSS/JS frontend (no bundler)
├── linux/
│   └── 70-vxe-r1.rules         # udev rules for non-root HID access on Linux
└── docs/
    ├── PROJECT_SPEC.md         # Architecture & protocol notes (Vietnamese)
    └── PROGRESS.md             # Phase checklist & hardware test log (Vietnamese)
```

## Linux Permissions (`udev`)

On Linux (e.g., Fedora), install the included `udev` rules so non-root users can access the mouse HID interfaces:

```bash
sudo cp linux/70-vxe-r1.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=usb && sudo udevadm settle
```

## Development & CLI Usage

Run unit tests for the workspace:

```bash
cargo test --workspace
```

Run the CLI (`vxe-cli`) for read-only inspection or verified updates:

```bash
# Scan VXE HID endpoints and inspect report descriptors
cargo run -p vxe-cli -- probe --all-vxe --descriptor

# Read battery level, voltage, charging state, and link status
cargo run -p vxe-cli -- battery --raw

# Read and decode current EEPROM config (optional hex dump)
cargo run -p vxe-cli -- config --dump-eeprom

# Examples of verified write commands
cargo run -p vxe-cli -- set-polling 1000
cargo run -p vxe-cli -- set-dpi 1 1600 --color 00D5FF
cargo run -p vxe-cli -- set-debounce 4
```

Run or build the Tauri desktop app (requires [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/) and `tauri-cli`):

```bash
cargo tauri dev
cargo tauri build
```

## Roadmap & Docs

- See [docs/PROJECT_SPEC.md](docs/PROJECT_SPEC.md) for architecture and protocol safety principles.
- See [docs/PROGRESS.md](docs/PROGRESS.md) for current progress (Phases 1–4 implemented; Wired `3554:F58F` end-to-end testing and Phase 5 button remapping / profiles / release packaging upcoming).

## License

MIT
