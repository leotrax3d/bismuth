# Bismuth

A free and open-source controller for Elgato Stream Deck devices, written in Rust.
Native on **Windows** and **Linux**, no Electron, no account, no telemetry.

> Bismuth is an independent project. It is **not affiliated with, endorsed by or
> sponsored by Elgato or Corsair**. "Stream Deck" is a trademark of its owner and is
> used here only to describe hardware compatibility.

## Status

Early development. Currently supported:

| Device            | VID:PID     | Keys | Status        |
|-------------------|-------------|------|---------------|
| Stream Deck MK.2  | 0FD9:0080   | 5×3  | ✅ in progress |

The USB HID protocol is implemented from scratch on top of [`hidapi`](https://crates.io/crates/hidapi);
no third-party Stream Deck crates are used.

## Building

```sh
cargo build --release
cargo run --release
```

Press **F12** in the app to open the component gallery.

### Hardware probe

```sh
cargo run --example probe
```

Colors every key, prints firmware and serial number and logs key presses.

### Linux

Install the udev rule so the device can be opened without root:

```sh
sudo cp assets/linux/70-bismuth.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Bismuth cannot use the device while another application (for example the official
Elgato software) holds it. Close that application first; Bismuth shows a notice when
the device is busy.

## Project layout

| Module      | Purpose                                                      |
|-------------|--------------------------------------------------------------|
| `device/`   | HID protocol, `DeckModel` trait, device thread, hot-plug      |
| `theme/`    | Design tokens (dark/light), fonts, icons                     |
| `ui/`       | Window, title bar, component library, gallery                 |
| `i18n/`     | English and German strings                                    |
| `platform/` | OS specific helpers (Windows, Linux)                          |

## Licenses

Bismuth is released under the [MIT License](LICENSE).
Bundled fonts: [Inter](https://rsms.me/inter/) (SIL OFL 1.1) and
[Lucide](https://lucide.dev/) icons (ISC), see `assets/fonts/`.
