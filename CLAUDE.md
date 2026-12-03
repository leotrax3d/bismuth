# Bismuth – FOSS-Controller für Elgato Stream Decks

Native Rust-App (Windows + Linux) als Ersatz für die offizielle Stream-Deck-Software.
Lizenz: MIT. „Not affiliated with Elgato/Corsair“, kein Elgato-Logo.

## Regeln
- Rust stable, GUI mit egui/eframe (wgpu). Keine Stream-Deck-Crates – Protokoll selbst implementieren, nur `hidapi` als USB-Transport.
- Gerät läuft im eigenen Thread, Kommunikation per Channel; die UI blockiert nie.
- Module: `device/` (Protokoll, Trait `DeckModel`), `render/`, `actions/`, `profile/`, `import/`, `platform/` (windows/linux), `ui/`, `theme/`, `i18n/` (DE/EN, keine hartcodierten Strings).
- Nach jeder Phase: `cargo build` + `cargo clippy -- -D warnings` sauber.

## Geräte
- Zuerst nur MK.2 (VID 0x0FD9, PID 0x0080): 5×3 Tasten, 72×72 JPEG, um 180° gedreht.
  Input ab Byte 4 (15 Bytes). Bild: 1024-Byte-Reports, Header [0x02,0x07,key,is_last,len_lo,len_hi,page_lo,page_hi] + 1016 Bytes.
  Helligkeit: Feature [0x03,0x08,%]. Reset: [0x03,0x02]. Firmware 0x05, Seriennr. 0x06.
- UI, Renderer und Profile richten sich immer nach `DeckModel` (Reihen, Spalten, Tastengröße), nie nach festen 5×3.
- Hot-Plug + Reconnect. Linux: udev-Regel mitliefern. Ist das Gerät von der Elgato-App belegt, klar in der UI anzeigen.

## Design (shadcn/ui-Stil, Layout wie die offizielle App)
- Zinc-Dark: bg #09090B, card #0F0F12, muted #18181B, border #27272A, fg #FAFAFA, muted-fg #A1A1AA, ring #D4D4D8, destructive #EF4444. Dazu ein Light-Theme.
- Radius 8 (Karten 12), 1 px Rahmen, keine Verläufe. Einziger Farbakzent: dezenter Bismut-Regenbogenschimmer (Logo, aktive Auswahl).
- Inter + Lucide-Icons eingebettet. 4-px-Raster. Animationen 150 ms ease-out.
- Eigene Komponenten in `ui/components/`: Button-Varianten, Input, Select, Switch, Slider, Tabs, Card, Badge, Tooltip, Dialog, Toast, Command-Palette, ScrollArea.
