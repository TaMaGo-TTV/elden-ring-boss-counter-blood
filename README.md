# Elden Ring Boss Counter

Zählt bei Elden Ring automatisch Bosskämpfe, Zeit und Tode und zeigt sie oben rechts im Spiel an.

![Ein Bosskampf: oben rechts steht der Name des Bosses, darunter Tode und Kampfzeit](bilder/im-kampf.png)

- zählt von allein mit, du musst nichts drücken
- Liste aller 207 Bosse aus Grundspiel und DLC: was ist besiegt, was fehlt noch
- jeder Charakter hat eigene Zahlen, gewechselt wird automatisch
- Statistik als eine schöne Datei zum Anschauen und Verschicken
- startet auf Wunsch von selbst mit und bietet neue Versionen an

Alle Bilder hier zeigen den echten Counter vor einer nachgestellten Szene mit Beispielzahlen, nicht das Spiel selbst.

## Herunterladen

Alle drei Programme liegen unter [Releases](https://github.com/TaMaGoAway/elden-ring-boss-counter-blood/releases/latest).
Eine EXE genügt, installiert wird nichts.

| | Blood-Version 2.2.1 | Rust-Version 2.2.1 | C++-Original 1.7.2 |
| --- | --- | --- | --- |
| Datei | `EldenRingBossCounter-Blood.exe` | `EldenRingBossCounter-Rust.exe` | `EldenRingBossCounter-Original-1.7.2.exe` |
| Sprache | Deutsch | Deutsch | Englisch |
| Start | wartet sofort neben der Uhr | wartet sofort neben der Uhr | fragt zuerst; „Play offline“ startet das Spiel ohne Anti-Cheat |
| Liste aller Bosse, Export, Updates, Autostart | ja | ja | nein |
| Braucht `VCRUNTIME140.dll` | ja | nein | nein |
| Quellcode | dieser Ordner | [`rust`](rust) | [`cpp`](cpp) |

Blood und Rust können genau dasselbe. Macht die Blood-Version Probleme, nimm die Rust-Version.
Alle drei nutzen dieselben Ergebnisse, beim Wechseln geht also nichts verloren. Es läuft immer nur eine davon.

- Windows warnt beim ersten Start eventuell, weil die Programme nicht signiert sind.
- Meldet Windows, dass `VCRUNTIME140.dll` fehlt, hilft das
  [Visual C++ Redistributable von Microsoft](https://aka.ms/vs/17/release/vc_redist.x64.exe) oder die Rust-Version.
- Hast du noch Version 2.0.0 oder 2.1.0, lade die neue einmal von Hand. Ab 2.2.0 meldet sich der Counter selbst.

## Benutzen (Blood- und Rust-Version)

1. `EldenRingBossCounter-Blood.exe` oder `EldenRingBossCounter-Rust.exe` starten. Es erscheint ein Symbol unten rechts neben der Uhr.
2. Elden Ring wie gewohnt starten, **offline und ohne Easy Anti-Cheat**. Bildschirmmodus: randloses Fenster.

Mehr ist nicht nötig. Der Counter findet das Spiel selbst, zählt, speichert und wartet danach auf den
nächsten Start.

### So sieht die Anzeige aus

| Bild | Bedeutung |
| --- | --- |
| ![Spielzeit und Tode](bilder/anzeige-warten.png) | **Unterwegs:** Spielzeit und alle Tode dieses Charakters. |
| ![Malenia, 62 Tode](bilder/anzeige-kampf.png) | **Im Bosskampf:** Name des Bosses, deine Tode bei ihm und die Kampfzeit aller Versuche zusammen. |
| ![Malenia in Rot umrandet, 63 Tode](bilder/anzeige-tod.png) | **Gestorben:** Linie und Tode werden rot, der Tod ist schon mitgezählt. |
| ![Malenia in Gold, besiegt](bilder/anzeige-sieg.png) | **Besiegt:** Der Name wird golden. |
| ![Nur Zeit und Tode](bilder/anzeige-klein.png) | **Kleine Ansicht** mit F8: im Kampf nur Kampfzeit und Tode. |

### Tasten im Spiel (freiwillig)

| Taste | Wirkung |
| --- | --- |
| F8 | Anzeige groß, klein oder aus |
| F7 | Liste öffnen und schließen |
| Entf | in der Liste: zwischen „Meine Kämpfe“ und „Alle Bosse“ wechseln |

### Liste „Meine Kämpfe“ (F7)

![Liste der eigenen Bosskämpfe mit Toden, Kampfzeit und Ergebnis](bilder/liste-meine-kaempfe.png)

Alle Bosse, gegen die dieser Charakter schon gekämpft hat, mit Toden, Kampfzeit und Ergebnis. Als besiegt gilt ein Boss,
sobald das Spiel selbst ihn so speichert.
Falls der Counter einmal danebenliegt, kannst du es hier berichtigen:

| Taste | Wirkung |
| --- | --- |
| Bild auf / ab | Boss wählen |
| Pos1 / Ende | einen Tod abziehen / dazuzählen |
| Einfg | Boss als besiegt oder offen markieren |

### Liste „Alle Bosse“ (F7, dann Entf)

![Alle Regionen mit Stand, rechts die Bosse von Limgrave, jeweils besiegt oder fehlt](bilder/liste-alle-bosse.png)

Alle 165 Bosse des Grundspiels und 42 aus „Shadow of the Erdtree“. Links stehen die Regionen mit ihrem Stand, rechts
die Bosse der gewählten Region mit Ort und „besiegt“ oder „fehlt“. Mit Bild auf / ab wählst du die Region, mit
Pos1 / Ende springst du zur ersten oder letzten.

Ob ein Boss besiegt ist, steht im Spielstand selbst. Darum stimmt die Liste auch für Siege, bei denen der Counter noch
nicht lief. Im New Game+ zählt der aktuelle Durchgang.

### Mehrere Charaktere

Jeder Charakter bekommt automatisch seine eigene Liste, sobald du ihn lädst. Zwei mit gleichem Namen unterscheidet der
Counter an der Spielzeit, einer davon heißt dann zum Beispiel „Tarnished (1)“.

### Statistik exportieren

![Die exportierte Seite: alle Charaktere, darunter Zahlen und Kämpfe des gewählten Charakters](bilder/export.png)

Rechtsklick auf das Symbol neben der Uhr, dann „Statistik exportieren“. Im Ordner Dokumente entsteht eine Datei wie
`Elden Ring Statistik 2027-01-01.html`, die sich gleich im Browser öffnet. Darin stehen alle Charaktere mit Spielzeit,
Toden, Kämpfen und allen Bossen. Ein Klick auf einen Charakter zeigt seine Zahlen, ein Klick auf eine Überschrift
sortiert, „Nur fehlende“ blendet die besiegten Bosse aus. Die Datei braucht kein Internet und lässt sich verschicken
oder drucken.

### Von selbst mitstarten

![Frage: Soll der Counter künftig von selbst da sein, wenn du Elden Ring spielst?](bilder/frage-autostart.png)

Beim ersten Start fragt der Counter einmal danach. Mit „Ja“ startet er mit Windows, wartet unsichtbar neben der Uhr und
zählt los, sobald Elden Ring läuft. Später änderst du das mit Rechtsklick auf das Symbol, „Automatisch starten und auf
Elden Ring warten“. Der Autostart merkt sich die EXE: Hast du sie verschoben oder zwischen Blood und Rust gewechselt,
hake es dort neu an.

### Updates

![Frage: Version 2.2.0 ist da, du hast 2.1.0. Jetzt laden und installieren?](bilder/frage-update.png)

Beim Start schaut der Counter auf GitHub nach einer neuen Version und fragt dich, bevor er etwas lädt. Nach „Ja“ prüft er
die Datei, tauscht sich aus und startet neu, deine Ergebnisse bleiben. Nach „Nein“ fragt er beim nächsten Start wieder.
Während Elden Ring läuft, fragt er nicht. Sonst nutzt der Counter das Internet nicht, und er verschickt keine Daten von dir.

## Gut zu wissen

- Passt zu Spielversion 1.17.2 (Datei-Version 2.7.2). Nach einem Spiel-Update können die Werte falsch sein;
  der Counter meldet das.
- Blood- und Rust-Version laufen beide im echten Spiel. Die Liste „Alle Bosse“ ist neu und bisher nur an einem
  nachgebauten Spiel geprüft.
- Er liest nur aus dem Speicher des Spiels und verändert dort nichts. Solange Easy Anti-Cheat läuft, pausiert er.
- Ergebnisse, Sicherungen und Protokoll liegen in `%APPDATA%\EldenRingBossCounter`.
- Für OBS: Browserquelle mit der Datei `obs\overlay.html` aus diesem Ordner.
- Stürzt der Counter ab, startet er sich neu und setzt den Kampf fort. Darum stehen im Task-Manager zwei Einträge.

## Selbst bauen

- **Blood-Version:** `build.ps1` ausführen. Erwartet [Blood](https://github.com/anomalyco/blood) 0.0.30 in
  `%USERPROFILE%\.blood`, clang und lld-link in `%USERPROFILE%\.blood\llvm\bin` und die Visual Studio Build Tools.
- **Rust-Version:** im Ordner `rust` den Befehl `cargo build --release` ausführen. Erwartet
  [Rust](https://rustup.rs) ab 1.85 und die Visual Studio Build Tools, sonst nichts. Die EXE liegt danach in
  `rust/target/release`.
- **C++-Original:** siehe [`cpp/README.md`](cpp/README.md). Die EXE hier ist mit Visual Studio 2022 gebaut.

**Neue Version veröffentlichen:** Die Nummer steht in `package.blood`, `main.blood` und `rust/Cargo.toml` und muss überall
gleich sein. Das Release auf GitHub heißt genauso, zum Beispiel `v2.3.0`, und die Dateien darin müssen
`EldenRingBossCounter-Blood.exe` und `EldenRingBossCounter-Rust.exe` heißen. Sonst findet der Counter das Update nicht.

## Lizenz und Herkunft

Mozilla Public License 2.0, siehe `LICENSE`.

- Das Original ist von kolozmieczem. Es liegt unverändert in `cpp`, bis auf einen umbenannten Parameter in
  `cpp/src/ui.hpp` (`small` heißt `compact`), damit Visual Studio es baut.
- Die Blood-Version und die Rust-Version sind Umschreibungen davon.
- Speicheradressen und Code-Muster stammen laut Original aus
  [SoulSplitter](https://github.com/FrankvdStam/SoulSplitter),
  [fromsoftware-rs](https://github.com/vswarte/fromsoftware-rs) und der Tabelle
  [The Grand Archives](https://github.com/The-Grand-Archives/Elden-Ring-CT-TGA).
- Die Liste aller Bosse in `res/bosses.txt` stammt aus [EROverlay](https://github.com/soarqin/EROverlay) von Soar Qin,
  MIT-Lizenz. Der Lizenztext steht in der Datei.
- Schrift: EB Garamond, SIL Open Font License, siehe `res/EBGaramond-OFL.txt`.

Kein offizielles Produkt von FromSoftware oder Bandai Namco.
