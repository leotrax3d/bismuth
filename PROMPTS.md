# Bismuth – Prompts für Claude Code
Vorher CLAUDE.md ins Repo legen. Prompts nacheinander, nach jedem testen.

## 1 – Fundament
Lies CLAUDE.md. Lege das Cargo-Projekt „bismuth“ an (MIT-LICENSE, README auf Englisch).
Baue das Design-System (Theme-Tokens Dark/Light, Fonts, alle Komponenten) mit einer Component-Gallery (F12) und eigener Titelleiste.
Implementiere dann `device/` für das MK.2 ohne Stream-Deck-Crates inkl. Device-Thread, Hot-Plug, Bild-Cache, Paging-Tests
und `examples/probe.rs` (färbt alle Tasten, loggt Tastendrücke).

## 2 – Hauptfenster
Baue das Hauptfenster wie die offizielle Stream-Deck-App im shadcn-Stil:
links Geräte-/Profil-Auswahl, Tastenraster aus `DeckModel`, Seiten-Tabs, darunter der Inspector für die gewählte Taste;
rechts eine durchsuchbare Sidebar mit einklappbaren Aktionskategorien. Drag & Drop, Kontextmenü,
Live-Feedback bei physischen Tastendrücken. Tastenbilder rendert `render/` (tiny-skia/resvg) – identisch für UI-Vorschau und Gerät.

## 3 – Aktionen & Profile
Aktions-Trait plus: Ordner/Seiten/Profilwechsel, Programm/URL öffnen (App-Icon aus der .exe ziehen), Hotkey, Text, Medien,
Multi-Aktion, Toggle, Soundboard, Live-Tasten (Uhr, CPU/RAM).
Profile als TOML mit Autosave, Import/Export, automatischer Profilwechsel nach aktivem Fenster (Windows + X11),
Einstellungen (Theme, Helligkeit, Bildschirmschoner, Autostart, Sprache), Tray-Icon, Toasts.

## 4 – Elgato-Import & Polish
Import aus der Elgato-App (ProfilesV2/V3 bzw. .streamDeckProfile): erst die echte Struktur auf meinem Rechner untersuchen
und in docs/elgato-format.md dokumentieren, dann Profile, Seiten, Ordner, Icons und bekannte Aktionen übernehmen;
Unbekanntes als Platzhalter markieren und im Import-Bericht auflisten.
Danach Polish: Command-Palette (Ctrl+K), Undo/Redo, Tastaturbedienung, Leer-/Fehlerzustände, Leerlauf-CPU < 1 %.
Mach Screenshots in Dark und Light, vergleiche sie mit ui.shadcn.com und behebe Abweichungen.
