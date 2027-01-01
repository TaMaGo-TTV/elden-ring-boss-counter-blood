# Elden Ring Boss Counter

Zählt bei Elden Ring automatisch Bosskämpfe, Zeit und Tode und zeigt sie oben rechts im Spiel an.

## Herunterladen

Alle drei Programme liegen unter [Releases](https://github.com/TaMaGo-TTV/elden-ring-boss-counter-blood/releases/latest).
Eine EXE genügt, installiert wird nichts.

| | Blood-Version 2.0.0 | Rust-Version 2.1.0 | C++-Original 1.7.2 |
| --- | --- | --- | --- |
| Datei | `EldenRingBossCounter.exe` | `EldenRingBossCounter-Rust.exe` | `EldenRingBossCounter-Original-1.7.2.exe` |
| Sprache | Deutsch | Deutsch | Englisch |
| Start | wartet sofort neben der Uhr | wartet sofort neben der Uhr | fragt zuerst; „Play offline“ startet das Spiel ohne Anti-Cheat |
| Mit Windows starten | per Rechtsklick | per Rechtsklick | nein |
| Braucht `VCRUNTIME140.dll` | ja | nein | nein |
| Quellcode | dieser Ordner | [`rust`](rust) | [`cpp`](cpp) |

Blood und Rust können genau dasselbe. Macht die Blood-Version Probleme, nimm die Rust-Version.
Alle drei nutzen dieselben Ergebnisse, beim Wechseln geht also nichts verloren. Es läuft immer nur eine davon.
„Mit Windows starten“ merkt sich eine EXE: nach einem Wechsel bitte in der neuen Version anhaken.

- Windows warnt beim ersten Start eventuell, weil die Programme nicht signiert sind.
- Meldet Windows, dass `VCRUNTIME140.dll` fehlt, hilft das
  [Visual C++ Redistributable von Microsoft](https://aka.ms/vs/17/release/vc_redist.x64.exe) oder die Rust-Version.
- Blood- und Rust-Version wurden gegen ein simuliertes Spiel getestet, im echten Spiel noch nicht.

## Benutzen (Blood- und Rust-Version)

1. `EldenRingBossCounter.exe` oder `EldenRingBossCounter-Rust.exe` starten. Es erscheint nur ein Symbol unten rechts neben der Uhr.
2. Elden Ring wie gewohnt starten, **offline und ohne Easy Anti-Cheat**. Bildschirmmodus: randloses Fenster.

Mehr ist nicht nötig. Der Counter findet das Spiel selbst, zählt, speichert und wartet danach auf den
nächsten Start.

**Automatisch mit Windows starten:** Rechtsklick auf das Symbol, dann „Mit Windows starten“.
Derselbe Klick schaltet es wieder aus. Wird die EXE danach verschoben, bitte einmal neu anhaken.

## Tasten im Spiel (freiwillig)

| Taste | Wirkung |
| --- | --- |
| F8 | Anzeige groß, klein oder aus |
| F7 | Liste aller Bosse |
| Bild auf / ab | in der Liste einen Boss wählen |
| Pos1 / Ende | einen Tod abziehen / dazuzählen |
| Einfg | Boss als besiegt oder offen markieren |

## Gut zu wissen

- Passt zu Spielversion 1.17.2 (Datei-Version 2.7.2). Nach einem Spiel-Update können die Werte falsch sein;
  der Counter meldet das.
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

## Lizenz und Herkunft

Mozilla Public License 2.0, siehe `LICENSE`.

- Das Original ist von kolozmieczem. Es liegt unverändert in `cpp`, bis auf einen umbenannten Parameter in
  `cpp/src/ui.hpp` (`small` heißt `compact`), damit Visual Studio es baut.
- Die Blood-Version und die Rust-Version sind Umschreibungen davon.
- Speicheradressen und Code-Muster stammen laut Original aus
  [SoulSplitter](https://github.com/FrankvdStam/SoulSplitter),
  [fromsoftware-rs](https://github.com/vswarte/fromsoftware-rs) und der Tabelle
  [The Grand Archives](https://github.com/The-Grand-Archives/Elden-Ring-CT-TGA).
- Schrift: EB Garamond, SIL Open Font License, siehe `res/EBGaramond-OFL.txt`.

Kein offizielles Produkt von FromSoftware oder Bandai Namco.
