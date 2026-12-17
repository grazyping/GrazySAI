# Aufzeichnung des Malvorgangs: Dateistruktur (`.gsrec`)

[English](40-recording.en.md) | [Русский](../40-recording.md) | [Українська](40-recording.uk.md) | **Deutsch** | [Français](40-recording.fr.md) | [Español](40-recording.es.md) | [Português](40-recording.pt.md) | [日本語](40-recording.ja.md) | [中文](40-recording.zh.md) | [한국어](40-recording.ko.md)

Eine Aufzeichnung ist eine Datei neben dem Bild (`picture.sai2.gsrec`), die nur angehängt wird. Code —
`crates/paint-formats/src/record.rs`, Menü und Fenster — `crates/paint-app/src/recording.rs`.

## Wie sie geschrieben wird

- Jede Ebene hat eine Nummer `Layer::uid` (eine kopierte Ebene bekommt ihre eigene). Die
  Nummerierung beginnt bei „Sekunde des Starts × 2²⁰", damit Nummern auch über Starts hinweg nicht
  wiederholen; wird eine Aufzeichnung fortgesetzt, erhalten Ebenen wieder die Nummern aus ihrem
  letzten Frame (gleiche Tiefe, Art und Name).
- Das Dokument führt ein Änderungsjournal (`Document::journal`): welche 256×256-Kacheln welcher
  Ebene sich geändert haben, welche Ebene als Ganzes geändert wurde (einfügen, löschen, Kurven,
  Maske), ob sich die Leinwand geändert hat. Geschichte, Undo und Redo füllen es.
- Einmal pro Fensterframe (nicht während eines Pinselstrichs) nimmt der Recorder das Journal und
  schreibt Kacheln, dann einen Frame — den Ebenenbaum mit Eigenschaften. Kompression und
  Schreibvorgänge auf dem Datenträger laufen in einem separaten Thread; die Datei wird nach jedem
  Frame gecleart, bei einem Absturz geht also höchstens ein Schritt verloren.
- Jeder Aufzeichnungsstart beginnt mit einem vollständigen Frame (Leinwand und alle Ebenen).

## Datensätze

Kopfzeile `GSREC\x01\0\0`, dann Datensätze: Art (1 Byte), Länge (u32 LE), Daten.

| Art | Daten |
|---|---|
| `K` Leinwand | Breite u32, Höhe u32, Hintergrund RGBA (A = 0 — transparent) |
| `C` Ebene geleert | Ebenennummer u64 |
| `T` Kachel | Ebenennummer u64, x i32, y i32 (in Kacheln), Flag: 1 — dann direkt RGBA8 256×256, deflate-komprimiert; 0 — Kachel ist leer |
| `S` gestoppt | leer: der Nutzer hat die Aufzeichnung gestoppt (das Öffnen des Bildes setzt sie nicht automatisch fort) |
| `F` Frame (Schritt) | Zeit in ms seit 1970 (u64), Hintergrund RGBA, Knotenanzahl u32, Knoten: Nummer u64, Tiefe u8, Flags u8 (1 sichtbar, 2 Ordner, 4 Clipping, 8 Durchreiche-Ordner), Deckkraft u8, Modus u8 (Index in `BlendMode::ALL`), Namenslänge u16, UTF-8-Name |

Ein durchschnittener letzter Datensatz (Absturz mitten im Schreibvorgang) wird beim Lesen übersprungen.

## Export

Kacheln werden pro Ebenennummer gesammelt; bei jedem gewählten Schritt wird ein Dokument aus dem
Frame-Baum gebaut (ausgeschlossene Ebenen sind unsichtbar), zusammengeführt, auf grade Seiten
herunterskaliert, mit einem Wasserzeichen versehen und in einen APNG-Frame verwandelt (`png`-Crate,
nur das geänderte Rechteck). Die Datei wird Satz für Satz gelesen, Kacheln bei Bedarf entpackt,
und das Video geht direkt auf die Platte: 1500 Pinselstriche auf einer 3000×3000-Leinwand
(95-MB-Aufzeichnung) Export in ~35 s mit ~110 MB Speicher. Die Schritte werden gleichmäßig gewählt,
damit das Video die gewählte Dauer hält; der letzte Schritt ist immer enthalten. Mit Passwort geht
das Video in ein zip mit AES-256-Verschlüsselung (`zip`-Crate).

Warum APNG statt MP4: H.264 und ähnliche Codecs sind patentbelastet, während APNG in jedem
Web-Browser geöffnet wird und von unserem eigenen Code geschrieben wird. AV1 (`rav1e`) kann
später hinzugefügt werden.