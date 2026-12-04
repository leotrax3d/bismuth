# Konzept: „Bit“ – das Pet auf dem Stream Deck

> Status: Entwurf, nicht implementiert.

## Idee

Auf dem Deck lebt eine kleine Kreatur. Sie wohnt auf den freien Tasten, reagiert auf
das, was am Rechner passiert, und braucht ab und zu etwas Aufmerksamkeit. Sie ist ein
Begleiter, kein Spiel, das einen unter Druck setzt: Wer sie ignoriert, bekommt
höchstens ein gelangweiltes Gesicht, nie ein totes Tier oder eine Strafe.

**Leitsätze**

1. **Stört nie die Arbeit.** Belegte Tasten sind tabu, und ein Tastendruck löst immer
   die Aktion der Taste aus, nie das Pet.
2. **Ehrlich lebendig.** Es reagiert auf echte Signale (CPU, Mikrofon, Uhrzeit,
   Tastendrücke) statt auf Zufall.
3. **Ruhig.** Es bewegt sich wenig, und jede Animation hat einen Anlass. Akku und USB
   werden geschont.
4. **Abschaltbar** mit einem Schalter, und ohne Datenverlust wieder einschaltbar.

## Der Charakter

- **Name:** „Bit“, in den Einstellungen umbenennbar.
- **Form:** Ein runder Bismut-Kristall mit Augen, aus treppenförmigen Stufen wie echte
  Bismutkristalle. Seine Oberfläche schimmert im Bismut-Regenbogen. Das ist der einzige
  Farbakzent und passt zum Logo.
- **Stil:** Pixel-Art im 24×24-Raster, skaliert auf die Tastengröße (72, 96 oder 120 px),
  also scharf auf jedem Modell. Hintergrund schwarz, damit die Taste „aus“ wirkt und das
  Pet darin schwebt.
- **Mimik:** Ausdruck vor allem über die Augen (offen, halb, geschlossen, Herzchen,
  Spirale) und eine kleine Mundlinie. Der Körper bleibt fast gleich, das hält die Zahl
  der Sprites klein.

## Wo es lebt

| Situation | Verhalten |
|---|---|
| Freie Tasten auf der aktuellen Seite | Läuft zwischen ihnen umher, Schritt für Schritt (ein Tastenwechsel etwa alle 5–20 s) |
| Keine freie Taste | Unsichtbar, schaut höchstens kurz am Rand des Bildschirmschoners vorbei |
| Bildschirmschoner aktiv | Hat das ganze Deck: wandert, schläft, spielt |
| Eigene „Zuhause“-Taste (optional) | Feste Taste, auf der es immer zu sehen ist, auch wenn alle anderen belegt sind |

Größere Bewegungen wie Springen oder Fallen nutzen dieselbe Technik wie die Diagramme
über mehrere Tasten: Ein Bild wird über benachbarte Tasten verteilt. So kann Bit über
die Lücke zwischen zwei Tasten springen.

## Stimmung und Bedürfnisse

Drei Werte von 0 bis 100, die sich langsam ändern:

| Wert | Steigt durch | Sinkt durch |
|---|---|---|
| **Energie** | Nacht- und Ruhezeiten, Schlafen | Viel Aktivität, hohe CPU-Last |
| **Laune** | Streicheln, Füttern, Benutzung des Decks | Lange Nichtbeachtung (langsam) |
| **Hunger** | Mit der Zeit (z. B. über 8 h von 0 auf 100) | „Füttern“-Taste |

Daraus ergibt sich ein **Zustand**, der das Aussehen bestimmt. Es gilt immer nur einer,
der Reihe nach geprüft:

1. **Schläft:** nachts (einstellbar, Standard 23–7 Uhr), bei Energie unter 15 oder nach
   10 Minuten ohne Aktivität. Augen zu, langsames „Zzz“.
2. **Reagiert auf ein Ereignis:** kurze Einmal-Animation, siehe unten.
3. **Hungrig:** Hunger über 70. Schaut auf die Füttern-Taste, Bauch knurrt.
4. **Gestresst:** CPU über 85 % für mehr als 10 s. Schwitzt und zittert leicht.
5. **Gelangweilt:** Laune unter 30. Sitzt, gähnt, schaut zur Seite.
6. **Zufrieden:** der Normalzustand. Läuft herum und blinzelt gelegentlich.

## Reaktionen auf den Rechner

| Signal (gibt es schon in Bismuth) | Reaktion |
|---|---|
| Mikrofon stumm (`audio.mic_muted`) | Hält sich die Hände vor den Mund |
| Lautsprecher stumm | Hält sich die Ohren zu |
| Kamera aktiv (`live.camera`) | Setzt sich gerade hin und winkt einmal |
| Musik läuft (eine App-Audio-Session aktiv) | Wippt im Takt (fester Rhythmus, keine Beat-Erkennung) |
| CPU-Last hoch | Schwitzt (Zustand „Gestresst“) |
| Download über 5 MB/s | Hält ein kleines Netz und fängt Pakete |
| Tastendruck auf einer Nachbartaste | Schaut zur gedrückten Taste |
| Profilwechsel | Kurzes Staunen, dann weiter |
| Gerät neu verbunden | Wacht mit dem Verbindungs-Sweep auf und streckt sich |

## Interaktion

Damit ein Tastendruck nie „verschluckt“ wird, interagiert man mit dem Pet nur auf
freien Tasten oder über eigene Aktionen:

- **Streicheln:** Drücken der freien Taste, auf der Bit gerade sitzt. Herzchenaugen,
  die Laune steigt.
- **Lange drücken:** Bit wird hochgehoben und zappelt. Beim Loslassen landet es dort.
- **Aktion „Pet füttern“** (neue Aktion, Kategorie „Live“): Futter erscheint auf der
  Taste, Bit läuft hin und frisst. Hunger 0, Laune +10.
- **Aktion „Pet rufen“:** Bit läuft zu dieser Taste. Nützlich als „Zuhause“-Taste.
- **Aktion „Pet-Status“:** Die Taste zeigt Bits Gesicht und einen kleinen Balken des
  dringendsten Bedürfnisses.

## Darstellung und Technik

**Animationen** als Sprite-Sheets (PNG, eingebettet), je 2–6 Frames:
`idle`, `blink`, `walk_l`, `walk_r`, `sleep`, `eat`, `happy`, `sweat`, `bored`,
`hush` (Mikrofon), `ears` (Ton aus), `wave`, `dance`, `jump`, `lifted`.
Etwa 15 Animationen mit zusammen rund 60 Frames.

**Bildrate:** höchstens 6 fps, und nur für die Tasten, die sich gerade ändern. Im Ruhezustand ein
Frame alle paar Sekunden (Blinzeln). Gesendet wird nur, was sich ändert, wie bei den
bestehenden Deck-Animationen (`deck_anim`). Der Leerlauf bleibt dadurch praktisch bei 0 % CPU.

**Einbindung in bestehende Module**

| Teil | Ort |
|---|---|
| Zustand, Bedürfnisse, Wegwahl (reine Logik, testbar) | neues `src/pet/mod.rs` |
| Sprites und Komposition auf Tastenbilder | `src/pet/sprites.rs`, nutzt `render` |
| Eingangssignale | vorhandenes `actions::live::LiveData` (Audio, Kamera, CPU, Netz) |
| Ausgabe auf das Deck | neue Ebene in `Editor::sync_device`, nach den `deck_anim`-Frames; nur auf freien Tasten |
| Vorschau im Fenster | dieselben Bilder in `ui/deck.rs`, damit das Fenster zeigt, was das Deck zeigt |
| Aktionen „füttern“, „rufen“, „Status“ | Katalog in `actions/mod.rs`, Kategorie „Live“ |
| Speicherstand | `pet.toml` im Konfigurationsordner (Name, Werte, letzte Aktualisierung), Teil der täglichen Backups |
| Einstellungen | Abschnitt „Pet“: an/aus, Name, Schlafenszeit, „nur im Bildschirmschoner“ |
| Texte | alles über `tr` (DE/EN) |

**Zeit während Bismuth aus ist:** Beim Start werden die Werte für die vergangene Zeit
nachgerechnet, aber begrenzt. Nach einem Urlaub ist Bit hungrig und freut sich, mehr nicht.

**Mehrere Decks:** Jedes Deck bekommt seine eigene Position, das Pet ist aber dasselbe.
Es kann ein Deck verlassen und auf dem anderen auftauchen. Das ist ein Kandidat für
später, nicht für die erste Version.

## Ausbaustufen

1. **MVP:** Bit sitzt auf einer freien Taste, blinzelt, schläft nachts und reagiert auf
   Mikrofon-Stumm und CPU-Last. Dazu Streicheln, Schalter in den Einstellungen und 5 Animationen.
2. **Leben:** Wandern zwischen freien Tasten, Hunger und Füttern, Laune, Speicherstand,
   alle Reaktionen auf den Rechner.
3. **Bühne:** Sprünge über mehrere Tasten, eigenes Programm im Bildschirmschoner,
   Zuhause-Taste.
4. **Später:** Accessoires, die durch Nutzung freigeschaltet werden (z. B. nach 1.000
   Tastendrücken ein Schal), Wanderung zwischen mehreren Decks, eigene Sprites über
   die Plugin-Schnittstelle.

## Entscheidungen

- Bit ist standardmäßig **aus** und wird nur auf Wunsch eingeschaltet.
- **Keine Geräusche.**
- **Eine einzige Figur:** Bit, so süß wie möglich.
