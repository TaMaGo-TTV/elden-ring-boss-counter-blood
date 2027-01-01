# Elden Ring Boss Counter (Blood-Version)

Zählt bei Elden Ring automatisch Bosskämpfe, Zeit und Tode und zeigt sie oben rechts im Spiel an.

## Benutzen

1. `EldenRingBossCounter.exe` starten. Es erscheint nur ein Symbol unten rechts neben der Uhr.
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
- Ergebnisse, Sicherungen und Protokoll liegen in `%APPDATA%\EldenRingBossCounter`. Das Format ist dasselbe wie
  beim Original 1.7.2, beide Versionen nutzen also dieselben Ergebnisse. Es läuft immer nur eine davon.
- Für OBS: Browserquelle mit der Datei `obs\overlay.html` aus diesem Ordner.
- Stürzt der Counter ab, startet er sich neu und setzt den Kampf fort. Darum stehen im Task-Manager zwei Einträge.

## Selbst bauen

`build.ps1` ausführen. Blood 0.0.30 und clang liegen in `%USERPROFILE%\.blood`.

## Lizenz

MPL-2.0, siehe `LICENSE`. Umgeschrieben aus „Elden Ring Boss Counter“ 1.7.2 von kolozmieczem (C++).
Schrift: EB Garamond, siehe `res/EBGaramond-OFL.txt`.
