//! Translations (English, German). All user-visible strings go through [`tr`].

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::De];
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::De => "Deutsch",
        }
    }
    /// Pick a language from the system locale (`LANG`, `LC_ALL`, Windows UI language).
    pub fn from_system() -> Lang {
        let env = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|k| std::env::var(k).ok())
            .unwrap_or_default();
        if env.to_lowercase().starts_with("de") || system_is_german() {
            Lang::De
        } else {
            Lang::En
        }
    }
}

#[cfg(windows)]
fn system_is_german() -> bool {
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // Primary language id 0x07 = German.
    (unsafe { GetUserDefaultUILanguage() } & 0x3FF) == 0x07
}

#[cfg(not(windows))]
fn system_is_german() -> bool {
    false
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == Lang::De as u8 {
        Lang::De
    } else {
        Lang::En
    }
}

/// Translate `key`. Unknown keys are returned unchanged (and are caught by a test).
pub fn tr(key: &'static str) -> &'static str {
    match STRINGS.iter().find(|(k, _, _)| *k == key) {
        Some((_, en, de)) => match lang() {
            Lang::En => en,
            Lang::De => de,
        },
        None => key,
    }
}

/// (key, English, German)
pub static STRINGS: &[(&str, &str, &str)] = &[
    ("app.name", "Bismuth", "Bismuth"),
    (
        "app.tagline",
        "Open-source Stream Deck controller",
        "Open-Source-Controller für Stream Decks",
    ),
    (
        "app.disclaimer",
        "Not affiliated with Elgato or Corsair.",
        "Nicht mit Elgato oder Corsair verbunden.",
    ),
    ("titlebar.minimize", "Minimize", "Minimieren"),
    ("titlebar.maximize", "Maximize", "Maximieren"),
    ("titlebar.restore", "Restore", "Wiederherstellen"),
    ("titlebar.close", "Close", "Schließen"),
    ("titlebar.theme", "Toggle theme", "Design wechseln"),
    (
        "titlebar.gallery",
        "Component gallery (F12)",
        "Komponenten-Galerie (F12)",
    ),
    ("device.title", "Device", "Gerät"),
    (
        "device.searching",
        "Searching for a Stream Deck…",
        "Suche nach einem Stream Deck…",
    ),
    (
        "device.searching.hint",
        "Plug in a supported device. It is detected automatically.",
        "Schließe ein unterstütztes Gerät an. Es wird automatisch erkannt.",
    ),
    ("device.connected", "Connected", "Verbunden"),
    ("device.disconnected", "Disconnected", "Getrennt"),
    ("device.busy", "Device in use", "Gerät belegt"),
    (
        "device.busy.elgato",
        "The Elgato Stream Deck app is using this device. Quit it (also from the tray) so Bismuth can connect.",
        "Die Elgato-Stream-Deck-App verwendet dieses Gerät. Beende sie (auch im Infobereich), damit Bismuth sich verbinden kann.",
    ),
    (
        "device.busy.other",
        "Another application is using this device. Close it so Bismuth can connect.",
        "Eine andere Anwendung verwendet dieses Gerät. Schließe sie, damit Bismuth sich verbinden kann.",
    ),
    (
        "device.busy.linux",
        "On Linux, also check that the udev rule is installed.",
        "Prüfe unter Linux auch, ob die udev-Regel installiert ist.",
    ),
    ("device.firmware", "Firmware", "Firmware"),
    ("device.serial", "Serial number", "Seriennummer"),
    ("device.keys", "Keys", "Tasten"),
    ("device.brightness", "Brightness", "Helligkeit"),
    (
        "device.preview",
        "Live key preview – press a key on the device.",
        "Live-Vorschau – drücke eine Taste am Gerät.",
    ),
    ("device.error", "Device error", "Gerätefehler"),
    ("toast.connected", "Device connected", "Gerät verbunden"),
    (
        "toast.disconnected",
        "Device disconnected",
        "Gerät getrennt",
    ),
    ("gallery.title", "Component gallery", "Komponenten-Galerie"),
    (
        "gallery.subtitle",
        "All building blocks of the Bismuth design system. Press F12 to close.",
        "Alle Bausteine des Bismuth-Designsystems. F12 schließt die Galerie.",
    ),
    ("gallery.tokens", "Color tokens", "Farb-Tokens"),
    ("gallery.typography", "Typography", "Typografie"),
    ("gallery.buttons", "Buttons", "Buttons"),
    ("gallery.inputs", "Inputs", "Eingaben"),
    ("gallery.controls", "Controls", "Steuerelemente"),
    ("gallery.tabs", "Tabs", "Tabs"),
    ("gallery.badges", "Badges", "Badges"),
    ("gallery.overlays", "Overlays", "Overlays"),
    ("gallery.icons", "Icons", "Icons"),
    ("gallery.scroll", "Scroll area", "Scrollbereich"),
    ("gallery.language", "Language", "Sprache"),
    ("gallery.heading", "Heading", "Überschrift"),
    (
        "gallery.body",
        "The quick brown fox jumps over the lazy dog.",
        "Zwölf Boxkämpfer jagen Viktor quer über den großen Sylter Deich.",
    ),
    (
        "gallery.muted",
        "Muted helper text for descriptions.",
        "Gedämpfter Hilfstext für Beschreibungen.",
    ),
    ("gallery.row", "Row", "Zeile"),
    ("button.default", "Default", "Standard"),
    ("button.secondary", "Secondary", "Sekundär"),
    ("button.outline", "Outline", "Umriss"),
    ("button.ghost", "Ghost", "Ghost"),
    ("button.destructive", "Destructive", "Löschen"),
    ("button.link", "Link", "Link"),
    ("button.small", "Small", "Klein"),
    ("button.large", "Large", "Groß"),
    ("button.disabled", "Disabled", "Deaktiviert"),
    ("button.with_icon", "New profile", "Neues Profil"),
    ("button.cancel", "Cancel", "Abbrechen"),
    ("button.continue", "Continue", "Weiter"),
    ("input.placeholder", "Profile name", "Profilname"),
    ("input.search", "Search actions…", "Aktionen suchen…"),
    ("select.placeholder", "Choose…", "Auswählen…"),
    ("select.option.obs", "Streaming", "Streaming"),
    ("select.option.work", "Work", "Arbeit"),
    ("select.option.gaming", "Gaming", "Gaming"),
    (
        "switch.autostart",
        "Start with system",
        "Mit dem System starten",
    ),
    ("switch.screensaver", "Screensaver", "Bildschirmschoner"),
    ("tabs.keys", "Keys", "Tasten"),
    ("tabs.pages", "Pages", "Seiten"),
    ("tabs.settings", "Settings", "Einstellungen"),
    (
        "tabs.content.keys",
        "Assign actions to keys by dragging them from the sidebar.",
        "Weise Tasten Aktionen zu, indem du sie aus der Seitenleiste ziehst.",
    ),
    (
        "tabs.content.pages",
        "Each profile can have several pages.",
        "Jedes Profil kann mehrere Seiten haben.",
    ),
    (
        "tabs.content.settings",
        "Device-specific settings live here.",
        "Hier liegen gerätespezifische Einstellungen.",
    ),
    ("badge.default", "Default", "Standard"),
    ("badge.secondary", "Secondary", "Sekundär"),
    ("badge.outline", "Outline", "Umriss"),
    ("badge.destructive", "Error", "Fehler"),
    ("tooltip.hover", "Hover me", "Zeig auf mich"),
    (
        "tooltip.text",
        "Tooltips explain icon-only buttons.",
        "Tooltips erklären Buttons ohne Text.",
    ),
    ("dialog.open", "Open dialog", "Dialog öffnen"),
    ("dialog.title", "Delete profile?", "Profil löschen?"),
    (
        "dialog.description",
        "This removes the profile and all of its pages. This cannot be undone.",
        "Damit werden das Profil und alle Seiten entfernt. Das kann nicht rückgängig gemacht werden.",
    ),
    ("toast.show", "Show toast", "Toast anzeigen"),
    (
        "toast.show_error",
        "Show error toast",
        "Fehler-Toast anzeigen",
    ),
    ("toast.sample.title", "Profile saved", "Profil gespeichert"),
    (
        "toast.sample.desc",
        "Your changes are stored automatically.",
        "Deine Änderungen werden automatisch gespeichert.",
    ),
    (
        "toast.error.title",
        "Something went wrong",
        "Etwas ist schiefgelaufen",
    ),
    (
        "toast.error.desc",
        "The device did not respond.",
        "Das Gerät hat nicht geantwortet.",
    ),
    ("palette.open", "Command palette", "Befehlspalette"),
    (
        "palette.placeholder",
        "Type a command or search…",
        "Befehl eingeben oder suchen…",
    ),
    ("palette.empty", "No results found.", "Keine Ergebnisse."),
    ("palette.group.general", "General", "Allgemein"),
    (
        "cmd.toggle_theme",
        "Toggle dark/light theme",
        "Dunkles/helles Design umschalten",
    ),
    (
        "cmd.toggle_gallery",
        "Toggle component gallery",
        "Komponenten-Galerie umschalten",
    ),
    ("cmd.language", "Switch language", "Sprache wechseln"),
    ("cmd.reset_device", "Reset device", "Gerät zurücksetzen"),
    (
        "cmd.test_pattern",
        "Show test pattern on device",
        "Testmuster auf dem Gerät anzeigen",
    ),
    ("device.none", "No device", "Kein Gerät"),
    ("profile.default", "Default", "Standard"),
    ("profile.new", "New profile", "Neues Profil"),
    ("profile.rename", "Rename profile", "Profil umbenennen"),
    ("profile.delete", "Delete profile", "Profil löschen"),
    ("page.label", "Page", "Seite"),
    ("page.add", "Add page", "Seite hinzufügen"),
    ("page.delete", "Delete page", "Seite löschen"),
    ("button.save", "Save", "Speichern"),
    ("key.copy", "Copy", "Kopieren"),
    ("key.paste", "Paste", "Einfügen"),
    ("key.cut", "Cut", "Ausschneiden"),
    ("key.clear", "Clear key", "Taste leeren"),
    ("sidebar.title", "Actions", "Aktionen"),
    (
        "sidebar.no_results",
        "No matching actions.",
        "Keine passenden Aktionen.",
    ),
    (
        "sidebar.drag_hint",
        "Drag onto a key, or double-click to assign to the selected key.",
        "Auf eine Taste ziehen oder doppelklicken, um sie der gewählten Taste zuzuweisen.",
    ),
    ("inspector.none", "Select a key", "Taste auswählen"),
    (
        "inspector.none.hint",
        "Click a key to edit it. Right-click for more options.",
        "Klicke auf eine Taste, um sie zu bearbeiten. Rechtsklick für weitere Optionen.",
    ),
    ("inspector.empty", "Empty key", "Leere Taste"),
    (
        "inspector.empty.hint",
        "Drag an action from the sidebar onto this key, or double-click one.",
        "Ziehe eine Aktion aus der Seitenleiste auf diese Taste oder doppelklicke eine.",
    ),
    ("inspector.title", "Title", "Titel"),
    (
        "inspector.title.placeholder",
        "Shown on the key",
        "Wird auf der Taste angezeigt",
    ),
    ("inspector.colors", "Colors", "Farben"),
    ("inspector.background", "Background", "Hintergrund"),
    ("inspector.foreground", "Foreground", "Vordergrund"),
    ("inspector.icon", "Icon", "Symbol"),
    ("inspector.no_icon", "No icon", "Kein Symbol"),
    ("category.navigation", "Navigation", "Navigation"),
    ("category.system", "System", "System"),
    ("category.media", "Media", "Medien"),
    ("category.device", "Stream Deck", "Stream Deck"),
    ("category.live", "Live keys", "Live-Tasten"),
    ("param.page", "Page", "Seite"),
    ("param.profile", "Profile", "Profil"),
    ("param.profile.placeholder", "Profile name", "Profilname"),
    ("param.path", "Program", "Programm"),
    (
        "param.path.placeholder",
        "Path or command",
        "Pfad oder Befehl",
    ),
    ("param.url", "URL", "URL"),
    ("param.hotkey", "Hotkey", "Tastenkürzel"),
    ("param.text", "Text", "Text"),
    (
        "param.text.placeholder",
        "Text to type",
        "Einzugebender Text",
    ),
    ("action.next_page", "Next page", "Nächste Seite"),
    ("action.prev_page", "Previous page", "Vorherige Seite"),
    ("action.goto_page", "Go to page", "Gehe zu Seite"),
    ("action.folder", "Folder", "Ordner"),
    ("action.switch_profile", "Switch profile", "Profil wechseln"),
    ("action.open_app", "Open program", "Programm öffnen"),
    ("action.open_url", "Open website", "Website öffnen"),
    ("action.hotkey", "Hotkey", "Tastenkürzel"),
    ("action.text", "Type text", "Text eingeben"),
    ("action.command", "Run command", "Befehl ausführen"),
    ("action.play_pause", "Play / Pause", "Wiedergabe / Pause"),
    ("action.next_track", "Next track", "Nächster Titel"),
    ("action.prev_track", "Previous track", "Vorheriger Titel"),
    ("action.volume_up", "Volume up", "Lauter"),
    ("action.volume_down", "Volume down", "Leiser"),
    ("action.mute", "Mute", "Stumm"),
    ("action.mic_mute", "Mute microphone", "Mikrofon stumm"),
    ("action.brightness_up", "Brightness up", "Heller"),
    ("action.brightness_down", "Brightness down", "Dunkler"),
    ("action.clock", "Clock", "Uhr"),
    ("action.cpu", "CPU usage", "CPU-Auslastung"),
    ("action.ram", "Memory usage", "Arbeitsspeicher"),
    ("category.multi", "Multi actions", "Multi-Aktionen"),
    ("category.soundboard", "Soundboard", "Soundboard"),
    ("param.command", "Command", "Befehl"),
    (
        "param.command.placeholder",
        "e.g. notepad.exe notes.txt",
        "z. B. notepad.exe notizen.txt",
    ),
    ("param.sound", "Sound file", "Sounddatei"),
    (
        "param.sound.placeholder",
        "WAV, MP3, OGG or FLAC",
        "WAV, MP3, OGG oder FLAC",
    ),
    ("action.back", "Back", "Zurück"),
    ("action.multi", "Multi action", "Multi-Aktion"),
    ("action.toggle", "Toggle", "Umschalter"),
    ("action.sound_play", "Play sound", "Sound abspielen"),
    (
        "action.sound_stop",
        "Stop all sounds",
        "Alle Sounds stoppen",
    ),
    ("file.profile", "Bismuth profile", "Bismuth-Profil"),
    ("file.audio", "Audio file", "Audiodatei"),
    ("profile.edit", "Edit profile", "Profil bearbeiten"),
    ("profile.name", "Name", "Name"),
    (
        "profile.apps",
        "Activate automatically for",
        "Automatisch aktivieren für",
    ),
    (
        "profile.apps.hint",
        "Program file names, separated by commas. Leave empty for a manual profile.",
        "Programmdateinamen, durch Kommas getrennt. Leer lassen für ein manuelles Profil.",
    ),
    ("profile.import", "Import profile…", "Profil importieren…"),
    ("profile.export", "Export profile…", "Profil exportieren…"),
    ("key.run", "Run", "Ausführen"),
    (
        "key.run.hint",
        "Run this key as if it was pressed on the device",
        "Taste ausführen, als wäre sie am Gerät gedrückt worden",
    ),
    ("folder.open", "Open folder", "Ordner öffnen"),
    ("folder.back", "Back", "Zurück"),
    ("button.browse", "Browse…", "Durchsuchen…"),
    ("inspector.title_off", "Title (off)", "Titel (aus)"),
    ("inspector.title_on", "Title (on)", "Titel (ein)"),
    ("inspector.icon_off", "Icon (off)", "Symbol (aus)"),
    ("inspector.icon_on", "Icon (on)", "Symbol (ein)"),
    ("inspector.app_icon", "Use app icon", "App-Symbol verwenden"),
    (
        "inspector.app_icon.hint",
        "Take the icon from the program file",
        "Symbol aus der Programmdatei übernehmen",
    ),
    (
        "inspector.image_set",
        "Showing a picture instead of an icon.",
        "Zeigt ein Bild statt eines Symbols.",
    ),
    ("inspector.image_remove", "Remove picture", "Bild entfernen"),
    ("inspector.steps", "Steps", "Schritte"),
    ("inspector.toggle_steps", "Actions", "Aktionen"),
    ("inspector.toggle_on", "On", "Ein"),
    ("inspector.toggle_off", "Off", "Aus"),
    ("inspector.step_none", "Choose action…", "Aktion wählen…"),
    ("inspector.delay_ms", "ms delay", "ms Pause"),
    ("inspector.add_step", "Add step", "Schritt hinzufügen"),
    ("tray.show", "Show Bismuth", "Bismuth anzeigen"),
    ("tray.quit", "Quit", "Beenden"),
    (
        "toast.profile_missing",
        "Profile not found",
        "Profil nicht gefunden",
    ),
    (
        "toast.profile_auto",
        "Profile switched",
        "Profil gewechselt",
    ),
    ("toast.imported", "Profile imported", "Profil importiert"),
    (
        "toast.import_failed",
        "Import failed",
        "Import fehlgeschlagen",
    ),
    ("toast.exported", "Profile exported", "Profil exportiert"),
    (
        "toast.export_failed",
        "Export failed",
        "Export fehlgeschlagen",
    ),
    (
        "toast.action_failed",
        "Action failed",
        "Aktion fehlgeschlagen",
    ),
    (
        "toast.no_app_icon",
        "No icon found in this file",
        "Kein Symbol in dieser Datei gefunden",
    ),
    ("cmd.settings", "Settings", "Einstellungen"),
    ("settings.title", "Settings", "Einstellungen"),
    ("settings.appearance", "APPEARANCE", "DARSTELLUNG"),
    ("settings.device", "DEVICE", "GERÄT"),
    ("settings.behavior", "BEHAVIOR", "VERHALTEN"),
    ("settings.theme", "Theme", "Design"),
    ("settings.system", "System", "System"),
    ("settings.dark", "Dark", "Dunkel"),
    ("settings.light", "Light", "Hell"),
    ("settings.language", "Language", "Sprache"),
    ("settings.screensaver", "Screensaver", "Bildschirmschoner"),
    (
        "settings.screensaver.hint",
        "Turn the keys off when idle",
        "Tasten bei Inaktivität ausschalten",
    ),
    ("settings.never", "Never", "Nie"),
    ("settings.minutes", "min", "Min."),
    (
        "settings.autostart",
        "Start with the system",
        "Mit dem System starten",
    ),
    (
        "settings.autostart.hint",
        "Starts minimized to the tray",
        "Startet minimiert im Tray",
    ),
    ("settings.tray", "Close to tray", "In den Tray schließen"),
    (
        "settings.tray.hint",
        "Keeps the deck working with the window closed",
        "Das Deck funktioniert weiter, auch wenn das Fenster zu ist",
    ),
    (
        "settings.auto_switch",
        "Switch profiles automatically",
        "Profile automatisch wechseln",
    ),
    (
        "settings.auto_switch.hint",
        "Follows the active window (Windows, X11)",
        "Folgt dem aktiven Fenster (Windows, X11)",
    ),
    ("profile.more", "More profile actions", "Weitere Profilaktionen"),
    ("action.placeholder", "Not supported", "Nicht unterstützt"),
    ("import.controller", "Controller", "Bedienelement"),
    ("import.step", "step", "Schritt"),
    ("import.toggle_first", "Toggle: only the first action of each state was imported", "Umschalter: Nur die erste Aktion je Zustand übernommen"),
    ("import.note.clock", "Bismuth clock (style not imported)", "Bismuth-Uhr (Stil nicht übernommen)"),
    ("import.note.media_key", "system media key", "System-Medientaste"),
    ("import.title", "Import from Elgato app", "Aus Elgato-App importieren"),
    ("import.description", "Profiles found in the official Stream Deck software. Nothing there is changed.", "Profile aus der offiziellen Stream-Deck-Software. Dort wird nichts verändert."),
    ("import.none", "No Elgato profiles found", "Keine Elgato-Profile gefunden"),
    ("import.none.hint", "Import a .streamDeckProfile file from the command palette instead.", "Importiere stattdessen eine .streamDeckProfile-Datei über die Befehlspalette."),
    ("import.pages", "pages", "Seiten"),
    ("import.go", "Import", "Importieren"),
    ("import.profiles", "profiles", "Profile"),
    ("import.report", "Import report", "Import-Bericht"),
    ("import.report.description", "Unsupported actions became placeholder keys (dashed icon). They keep their picture and do nothing.", "Nicht unterstützte Aktionen wurden zu Platzhaltern (gestricheltes Symbol). Sie behalten ihr Bild und tun nichts."),
    ("import.keys", "keys", "Tasten"),
    ("import.placeholders", "Placeholders", "Platzhalter"),
    ("import.approximated", "Approximated", "Angenähert"),
    ("import.skipped", "Skipped", "Übersprungen"),
    ("import.file", "Import Elgato file…", "Elgato-Datei importieren…"),
    ("import.file_filter", "Stream Deck profile", "Stream-Deck-Profil"),
    ("button.done", "Done", "Fertig"),
    ("cmd.undo", "Undo", "Rückgängig"),
    ("cmd.redo", "Redo", "Wiederholen"),
    ("cmd.shortcuts", "Keyboard shortcuts", "Tastenkürzel"),
    ("cmd.palette", "Command palette", "Befehlspalette"),
    ("cmd.undo_redo", "Undo / redo", "Rückgängig / Wiederholen"),
    ("shortcut.select", "Select key", "Taste auswählen"),
    ("shortcut.run", "Run key / open folder", "Taste ausführen / Ordner öffnen"),
    ("shortcut.clipboard", "Copy, cut, paste key", "Taste kopieren, ausschneiden, einfügen"),
    ("shortcut.pages", "Previous / next page", "Vorherige / nächste Seite"),
    ("shortcut.deselect", "Clear selection", "Auswahl aufheben"),
    ("deck.empty_page", "Drag actions from the right onto a key", "Ziehe Aktionen von rechts auf eine Taste"),
    ("inspector.placeholder", "Imported action that Bismuth cannot run:", "Importierte Aktion, die Bismuth nicht ausführen kann:"),
    ("installer.window", "Bismuth Setup", "Bismuth-Setup"),
    ("installer.title", "Install Bismuth", "Bismuth installieren"),
    ("installer.update", "Update available", "Update verfügbar"),
    ("installer.update.body", "Installed version:", "Installierte Version:"),
    ("installer.installed", "Bismuth is installed", "Bismuth ist installiert"),
    ("installer.installed.body", "Installed version:", "Installierte Version:"),
    ("installer.start_menu", "Start menu entry", "Eintrag im Startmenü"),
    ("installer.start_menu.hint", "Find Bismuth like any other app", "Bismuth wie jede andere App finden"),
    ("installer.desktop", "Desktop shortcut", "Verknüpfung auf dem Desktop"),
    ("installer.desktop.hint", "An icon on the desktop", "Ein Symbol auf dem Desktop"),
    ("installer.install", "Install", "Installieren"),
    ("installer.do_update", "Update", "Aktualisieren"),
    ("installer.reinstall", "Reinstall", "Neu installieren"),
    ("installer.open_installed", "Open installed version", "Installierte Version öffnen"),
    ("installer.portable", "Run without installing", "Ohne Installation starten"),
    ("installer.working", "Installing…", "Wird installiert…"),
    ("install.step.stop", "Closing running Bismuth…", "Laufendes Bismuth wird beendet…"),
    ("install.step.copy", "Copying files…", "Dateien werden kopiert…"),
    ("install.step.shortcuts", "Creating shortcuts…", "Verknüpfungen werden erstellt…"),
    ("install.step.register", "Registering the app…", "App wird registriert…"),
    ("install.step.done", "Finishing…", "Wird abgeschlossen…"),
    ("installer.done", "Ready to go", "Fertig"),
    ("installer.done.body", "Bismuth is installed. No admin rights were needed.", "Bismuth ist installiert. Adminrechte waren nicht nötig."),
    ("installer.launch", "Start Bismuth", "Bismuth starten"),
    ("installer.uninstall", "Uninstall Bismuth", "Bismuth deinstallieren"),
    ("installer.uninstall.body", "Removes the program, shortcuts and autostart.", "Entfernt Programm, Verknüpfungen und Autostart."),
    ("installer.remove_data", "Also delete profiles and settings", "Auch Profile und Einstellungen löschen"),
    ("installer.remove_data.hint", "Off: they stay for a later installation", "Aus: Sie bleiben für eine spätere Installation erhalten"),
    ("installer.uninstalled", "Bismuth was removed", "Bismuth wurde entfernt"),
    ("installer.uninstalled.body", "Thanks for trying it.", "Danke fürs Ausprobieren."),
    ("installer.failed", "Something went wrong", "Etwas ist schiefgelaufen"),
    ("installer.failed.body", "Nothing was changed that cannot be repeated.", "Ein erneuter Versuch ist gefahrlos möglich."),
    ("installer.retry", "Try again", "Erneut versuchen"),
    ("action.first_page", "First page", "Erste Seite"),
    ("action.next_profile", "Next profile", "Nächstes Profil"),
    ("action.http", "HTTP request", "HTTP-Anfrage"),
    ("action.screenshot", "Screenshot", "Bildschirmfoto"),
    ("action.lock", "Lock screen", "Bildschirm sperren"),
    ("action.sleep", "Sleep", "Energiesparmodus"),
    ("action.stop", "Stop", "Stopp"),
    ("action.brightness_set", "Set brightness", "Helligkeit setzen"),
    ("action.screen_off", "Deck off", "Deck aus"),
    ("action.date", "Date", "Datum"),
    ("action.counter", "Counter", "Zähler"),
    ("action.stopwatch", "Stopwatch", "Stoppuhr"),
    ("action.countdown", "Timer", "Timer"),
    ("param.percent", "Percent", "Prozent"),
    ("param.request", "Request", "Anfrage"),
    ("param.duration", "Duration", "Dauer"),
    ("inspector.hold", "Hold", "Halten"),
    ("inspector.hold_reset", "Reset", "Zurücksetzen"),
    ("key.duplicate", "Duplicate", "Duplizieren"),
    ("page.duplicate", "Duplicate page", "Seite duplizieren"),
    ("profile.duplicate", "Duplicate profile", "Profil duplizieren"),
    ("profile.copy_suffix", "(copy)", "(Kopie)"),
    ("shortcut.goto_page", "Go to page", "Zu Seite springen"),
    ("inspector.section.look", "Appearance", "Aussehen"),
    ("inspector.section.action", "Action", "Aktion"),
    ("settings.deck_anim", "Deck animations", "Animationen auf dem Deck"),
    ("settings.deck_anim.hint", "Connect sweep, page wave, press feedback", "Begrüßung, Seitenwechsel-Welle, Tastendruck"),
    ("action.disk", "Disk usage", "Speicherplatz"),
    ("action.net_down", "Download rate", "Download-Rate"),
    ("action.net_up", "Upload rate", "Upload-Rate"),
    ("action.uptime", "Uptime", "Laufzeit"),
    ("inspector.chart", "Chart", "Diagramm"),
    ("inspector.chart_keys", "keys wide", "Tasten breit"),
    ("param.app", "App", "App"),
    ("action.app_up", "App louder", "App lauter"),
    ("action.app_down", "App quieter", "App leiser"),
    ("action.app_mute", "Mute app", "App stumm"),
    ("action.camera", "Camera status", "Kamera-Status"),
    ("live.camera_on", "Live", "Aktiv"),
    ("live.camera_off", "Off", "Aus"),
    ("live.app_idle", "–", "–"),
    ("param.plugin", "Plugin action", "Plugin-Aktion"),
    ("action.plugin", "Plugin", "Plugin"),
    ("plugin.none", "No plugins installed yet.", "Noch keine Plugins installiert."),
    ("plugin.open_folder", "Open plugin folder", "Plugin-Ordner öffnen"),
    ("profile.empty", "Empty profile", "Leeres Profil"),
    ("template.streaming", "Streaming", "Streaming"),
    ("template.call", "Video call", "Videocall"),
    ("template.coding", "Coding", "Coding"),
    ("template.media", "Media", "Medien"),
    ("template.gaming", "Gaming", "Gaming"),
    ("template.office", "Office", "Büro"),
    ("template.music", "Music production", "Musikproduktion"),
    ("settings.backups", "Backups", "Backups"),
    ("settings.backups.none", "The first backup is made today.", "Das erste Backup wird heute erstellt."),
    ("settings.backups.profiles", "profiles", "Profile"),
    ("settings.backups.restore", "Restore", "Wiederherstellen"),
    ("toast.restored", "Backup restored", "Backup wiederhergestellt"),
    ("toast.restore_failed", "Restore failed", "Wiederherstellen fehlgeschlagen"),
    ("tpl.scene1", "Scene 1", "Szene 1"),
    ("tpl.scene2", "Scene 2", "Szene 2"),
    ("tpl.scene3", "Scene 3", "Szene 3"),
    ("tpl.share", "Share", "Teilen"),
    ("tpl.end", "End", "Auflegen"),
    ("tpl.run", "Run", "Start"),
    ("tpl.stop", "Stop", "Stopp"),
    ("tpl.save", "Save", "Sichern"),
    ("tpl.find", "Find", "Suchen"),
    ("tpl.focus", "Focus", "Fokus"),
    ("tpl.clip", "Clip", "Clip"),
    ("tpl.copy", "Copy", "Kopieren"),
    ("tpl.paste", "Paste", "Einfügen"),
    ("tpl.undo", "Undo", "Rückgängig"),
    ("tpl.redo", "Redo", "Wiederh."),
    ("tpl.desktop", "Desktop", "Desktop"),
    ("tpl.explorer", "Files", "Dateien"),
    ("tpl.play", "Play", "Play"),
    ("tpl.start", "Start", "Anfang"),
    ("tpl.metronome", "Click", "Metronom"),
    ("inspector.icon_search", "Search icons…", "Icons suchen…"),
    ("inspector.icon_none", "No icon found", "Kein Icon gefunden"),
    ("action.vol_set", "Set volume", "Lautstärke setzen"),
    ("action.open_folder", "Open folder", "Ordner öffnen"),
    ("action.win_min", "Minimize window", "Fenster minimieren"),
    ("action.win_max", "Maximize window", "Fenster maximieren"),
    ("inspector.row", "Row", "Reihe"),
    ("inspector.col", "Column", "Spalte"),
    ("inspector.sequence", "Sequence", "Ablauf"),
    ("inspector.sequence_empty", "No steps yet. Add the actions this key runs one after another.", "Noch keine Schritte. Füge die Aktionen hinzu, die diese Taste nacheinander ausführt."),
    ("inspector.step_remove", "Remove step", "Schritt entfernen"),
    ("library.title", "My actions", "Meine Aktionen"),
    ("library.new_folder", "New folder", "Neuer Ordner"),
    ("library.folder", "Folder", "Ordner"),
    ("library.empty", "Save configured keys here with the bookmark button in the key settings.", "Speichere konfigurierte Tasten hier über das Lesezeichen in den Tasten-Einstellungen."),
    ("library.folder_empty", "Empty", "Leer"),
    ("library.delete_folder", "Delete folder", "Ordner löschen"),
    ("library.remove", "Remove", "Entfernen"),
    ("library.save", "Save to My actions", "In „Meine Aktionen“ speichern"),
    ("library.saved", "Saved", "Gespeichert"),
    ("inspector.back", "Back to actions", "Zurück zu den Aktionen"),
    ("hotkey.record", "Click and press keys", "Klicken und Tasten drücken"),
    ("hotkey.recording", "Press the combination…", "Kombination drücken …"),
    ("hotkey.hint", "Click, then press the key combination. Esc cancels.", "Klicken, dann die Tastenkombination drücken. Esc bricht ab."),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_unique_and_translated() {
        let mut keys: Vec<_> = STRINGS.iter().map(|(k, _, _)| *k).collect();
        keys.sort();
        let n = keys.len();
        keys.dedup();
        assert_eq!(n, keys.len(), "duplicate i18n keys");
        assert!(
            STRINGS
                .iter()
                .all(|(_, en, de)| !en.is_empty() && !de.is_empty())
        );
    }

    #[test]
    fn all_used_keys_exist() {
        // Every literal key passed to tr in the source tree must be in STRINGS.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = Vec::new();
        visit(&root, &mut |src| {
            for (i, _) in src.match_indices("tr(\"") {
                // Skip e.g. `push_str("…")`: the call must be a bare `tr(`.
                if src[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
                {
                    continue;
                }
                let part = &src[i + 4..];
                if let Some(end) = part.find('"') {
                    let key = &part[..end];
                    if !STRINGS.iter().any(|(k, _, _)| *k == key) {
                        missing.push(key.to_owned());
                    }
                }
            }
        });
        assert!(missing.is_empty(), "missing i18n keys: {missing:?}");
    }

    fn visit(dir: &std::path::Path, f: &mut dyn FnMut(&str)) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                visit(&p, f);
            } else if p.extension().is_some_and(|x| x == "rs") {
                f(&std::fs::read_to_string(&p).unwrap());
            }
        }
    }
}
