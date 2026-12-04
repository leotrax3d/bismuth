# Bismuth

A free and open-source controller for Elgato Stream Deck hardware, written in Rust.
Native on **Windows** and **Linux**: no Electron, no account, no telemetry.

> **Bismuth is an independent project. It is not affiliated with, endorsed by or
> sponsored by Elgato or Corsair.** "Elgato" and "Stream Deck" are trademarks of
> Corsair Memory, Inc. They are used here only to say which hardware Bismuth works
> with. Bismuth contains no code, firmware, artwork or other files from Elgato.

![Main window](docs/screenshots/main-dark.png)

## Features

- **Keys:** open apps, websites and folders, hotkeys, text, media keys, multi actions,
  toggles, soundboard, HTTP requests, screenshots, lock, sleep, window actions
- **Live keys:** clock, date, CPU, RAM, disk, network, uptime, counters, timers.
  CPU, RAM and network can also be drawn as a smooth chart that spans several keys.
- **Audio:** per-app volume and mute (for example Spotify or Discord), with the level
  shown on the key; mute, microphone and camera keys show the real system state
- **Profiles:** pages, folders, templates (streaming, video call, coding, media),
  automatic switching by the active app, import and export, undo and redo
- **Safety:** automatic daily backups that can be restored from the settings
- **Plugins:** any script or program can add actions (see below)
- **Several decks at once**, hot-plug and reconnect, brightness and screensaver
- **Import** of profiles from the official software, so switching over is easy
- English and German interface, dark and light theme, command palette (Ctrl+K)

![A CPU chart across three keys](docs/screenshots/chart-keys.png)

## Supported devices

| Device             | USB ID      | Keys | Status                 |
|--------------------|-------------|------|------------------------|
| Stream Deck MK.2   | 0FD9:0080   | 5×3  | tested                 |
| Stream Deck MK.2   | 0FD9:00A5   | 5×3  | should work, untested  |
| Stream Deck (v2)   | 0FD9:006D   | 5×3  | should work, untested  |
| Stream Deck XL     | 0FD9:006C / 008F | 8×4 | should work, untested |
| Stream Deck +      | 0FD9:0084   | 4×2  | keys only, untested    |
| Stream Deck Neo    | 0FD9:009A   | 4×2  | keys only, untested    |

The Mini and the first-generation Stream Deck use an older protocol and are not
supported yet. Reports from owners of the untested models are very welcome.

The USB protocol is implemented from scratch on top of
[`hidapi`](https://crates.io/crates/hidapi), based on public community documentation.

## Install and build

Build it with a current stable Rust toolchain:

```sh
cargo build --release
```

On Windows the release build offers to install itself (Start menu entry, autostart);
`--portable` runs it without installing.

### Linux

Install the udev rule so the device can be opened without root:

```sh
sudo cp assets/linux/70-bismuth.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Per-app volume uses `pactl` (PulseAudio or PipeWire). Window actions use `xdotool`
and `wmctrl`.

Bismuth cannot use a device while another program, such as the official software,
holds it. Close that program first; Bismuth shows a notice when the device is busy.

## Plugins

A plugin is a folder with a `plugin.toml` in the plugin folder
(`%APPDATA%\Bismuth\plugins` on Windows, `~/.config/bismuth/plugins` on Linux):

```toml
name = "Coin"
command = "python coin.py"   # runs inside the plugin folder

[[actions]]
id = "flip"
name = "Flip a coin"
icon = "repeat"              # any Lucide icon name
poll = 0                     # seconds between title updates, 0 = only on press
```

For each event Bismuth starts the command and writes one JSON line to its stdin:
`{"event":"press","action":"flip","param":"…"}`. The plugin may answer with one JSON line,
for example `{"title":"Heads","icon":"sun"}`, which is shown on the key.
A complete example is in [`examples/plugins/coin`](examples/plugins/coin).

## Project layout

| Module      | Purpose                                                    |
|-------------|------------------------------------------------------------|
| `device/`   | USB protocol, device models, device thread, hot-plug       |
| `render/`   | Key images (the same image is shown in the app and on the deck) |
| `actions/`  | Action catalog, live values, plugins                       |
| `profile/`  | Profiles, settings, templates, backups                     |
| `import/`   | Import from the official software's profile format         |
| `platform/` | Windows and Linux specifics (audio, tray, installer)       |
| `ui/`       | Main window and component library                          |
| `theme/`    | Design tokens, fonts, icons                                |
| `i18n/`     | English and German strings                                 |

## Licenses

Bismuth is released under the [MIT License](LICENSE).

Bundled third-party assets:

- [Inter](https://rsms.me/inter/) font, SIL Open Font License 1.1, see
  [`assets/fonts/Inter-LICENSE.txt`](assets/fonts/Inter-LICENSE.txt)
- [Lucide](https://lucide.dev/) icons, ISC License, see
  [`assets/fonts/Lucide-LICENSE.txt`](assets/fonts/Lucide-LICENSE.txt)
