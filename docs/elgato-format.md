# Elgato Stream Deck profile format (as found on disk)

Examined on Windows 11 with Stream Deck software storing profiles in **ProfilesV3**
(December 2026). Everything below marked *observed* was seen in real files; *assumed*
items were not present on the test machine and follow Elgato's SDK docs or naming.

## Locations

| What | Path |
|---|---|
| Live profiles | `%APPDATA%\Elgato\StreamDeck\ProfilesV3\<PROFILE-UUID>.sdProfile\` *(observed)* |
| Older installs | `%APPDATA%\Elgato\StreamDeck\ProfilesV2\…` *(assumed, not present here)* |
| Daily backups | `%APPDATA%\Elgato\StreamDeck\BackupV3\Stream Deck - <date>.streamDeckProfilesBackup` – a ZIP containing `Profiles/<UUID>.sdProfile/…` and `Resources/manifest.json` *(observed)* |
| Single export | `<name>.streamDeckProfile` – a ZIP containing one `<UUID>.sdProfile/` tree *(assumed same layout as backups)* |

Linux has no official app; the importer reads the same files when copied over.

## Profile: `<UUID>.sdProfile/manifest.json`

```json
{
  "AppIdentifier": "C:\\…\\chrome.exe",   // optional; "*" = default profile, absent = manual
  "Device": { "Model": "20GBA9901", "UUID": "@(1)[4057/128/A00SA5432IX19Z]" },
  "Name": "Chrome",
  "Pages": { "Current": "<page-uuid>", "Default": "<page-uuid>", "Pages": ["<page-uuid>", …] },
  "Version": "3.0",
  "InstalledByPluginUUID": "…", "ReadOnly": false            // optional
}
```

* `Device.Model` `20GBA9901` is the Stream Deck MK.2; the device UUID contains
  `VID/PID/serial` in decimal (`4057/128` = `0x0FD9/0x0080`). Other models seen:
  `VSD2/WiFi` (virtual Stream Deck on a phone), `UI Stream Deck`.
* `Pages.Pages` lists the normal pages in order. `Default` points to an (often empty,
  70-byte) page; `Current` is the page shown last.
* Page UUIDs are lower case in JSON but the directories are **upper case**.

## Page: `<UUID>.sdProfile/Profiles/<PAGE-UUID>/manifest.json`

```json
{ "Controllers": [ { "Type": "Keypad", "Actions": { "<col>,<row>": Action, … } } ],
  "Icon": "", "Name": "" }
```

* Keys are addressed as **`"column,row"`** (on the MK.2: `0,0` … `4,2`).
* Only `Keypad` controllers were observed (dials/touch strips: `Encoder`, *assumed*).
* Folder pages are page directories that are **not** in `Pages.Pages`; they are reached
  through an *Open Folder* action (`profile.openchild`).
* Images referenced by states live in `<PAGE-UUID>/Images/<ID>.png` (144×144 or 288×288,
  full-key artwork including the background). Some profiles also have a top-level `Images/`.

## Action

```json
{
  "UUID": "com.elgato.streamdeck.system.hotkey",   // action type
  "Name": "Hotkey",
  "Plugin": { "Name": "…", "UUID": "…", "Version": "1.0" },
  "Settings": { … },                                // action specific, may be null
  "State": 0,                                       // current state index
  "States": [ { "Image": "Images/X.png", "Title": "…", "ShowTitle": true,
                "TitleColor": "#ffffff", "TitleAlignment": "top|middle|bottom",
                "FontSize": 12, "FontFamily": "", … } ],
  "Actions": [ { "Actions": [Action, …] }, { "Actions": […] } ]   // multi actions only
}
```

## Action types and their settings (observed unless noted)

| UUID | Settings | Bismuth |
|---|---|---|
| `com.elgato.streamdeck.system.hotkey` | `Hotkeys`: list of up to 4 entries `{KeyCtrl, KeyShift, KeyOption (Alt), KeyCmd (Win), VKeyCode}`; unused entries have `VKeyCode = -1` | `sys.hotkey` (several entries → multi action) |
| `…system.text` | `pastedText`, `isSendingEnter`, `isTypingMode` | `sys.text` (Enter appended as `\n`) |
| `…system.openapp` | `exec`, `args`, `is_bundle`, `bundle_id` (Store apps: `Pkg!App`) | `sys.open_app` (Store apps via `shell:AppsFolder\<bundle_id>`; args → `sys.command`) |
| `…system.website` | `path`, `openInBrowser` | `sys.open_url` |
| `…system.multimedia` | `actionIdx` (0 Play/Pause, 1 Next, 2 Previous, 3 Mute, 4 Vol+, 5 Vol−; missing = 0 – order *assumed*) | `media.*` |
| `com.elgato.streamdeck.multiactions.routine` | — ; steps in `Actions[0].Actions` | `multi.sequence` |
| `…multiactions.routine2` | toggle: `Actions[0]` on, `Actions[1]` off *(assumed)* | `multi.toggle` |
| `…multiactions.delay` | `delay` (ms), only inside multi actions | step delay |
| `com.elgato.streamdeck.profile.openchild` | `ProfileUUID` = folder page UUID | `nav.folder` |
| `…profile.backtoparent` | — | `nav.back` |
| `…profile.rotate` | `ProfileUUID`, `PageIndex` | `nav.profile` (by name) |
| `com.elgato.streamdeck.page.next` / `.previous` | — (`next` *assumed*) | `nav.next_page` / `nav.prev_page` |
| `com.elgato.clocks.action` | clock style | `live.clock` |
| `com.elgato.spotify.player-control` | `multimediaCommand` | media key (approximation) |
| anything else (`com.corsair.icue.*`, `com.elgato.zoom.*`, `…volume-controller.*`, `…window-mover.*`, …) | plugin specific | placeholder (listed in the import report) |

## Import rules in Bismuth

* Profile name, `AppIdentifier` (executable file name → automatic switch), pages in
  `Pages.Pages` order, folder pages, key images (copied into Bismuth's icon cache and shown
  full-key), state titles (`ShowTitle`, `TitleColor`).
* Keys outside the connected device's layout are skipped and reported.
* Unknown actions become placeholder keys that keep their picture and title and do nothing.
