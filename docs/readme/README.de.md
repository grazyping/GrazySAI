# GrazySAI

[English](../../README.md) | [Русский](README.ru.md) | [Українська](README.uk.md) | **Deutsch** | [Français](README.fr.md) | [Español](README.es.md) | [Português](README.pt.md) | [日本語](README.ja.md) | [中文](README.zh.md) | [한국어](README.ko.md)

**Ein kostenloses Malprogramm für Zeichnen und Animationen, mit einem Gefühl und
einer Pinsel-Engine, die PaintTool SAI 2 nachgebildet sind.** Es läuft unter
Windows, Linux, FreeBSD und Android, arbeitet mit Grafiktabletts, öffnet `.sai2`-
Dateien und liest `.sai`-Dateien von PaintTool SAI 1. Version 1.5.1.

![GrazySAI: das Malefenster mit Navigator, Farbrad, Ebenen und Werkzeugen](../screenshot.png)

## In einer Minute ausprobieren

1. Öffnen Sie [**Releases**](https://github.com/grazyping/GrazySAI/releases/latest) und wählen Sie die Datei für Ihr System.
2. Entpacken Sie auf dem Computer das Archiv und starten Sie das Programm. Installieren Sie unter Android die signierte APK.
   - **Android 10+ (ARM64)** — [`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)
   - **Windows**: `GrazySAI-…-windows-x86_64.zip` → `GrazySAI.exe` (für Windows 7 und 8 gibt es ein eigenes Archiv).
   - **Linux**: `GrazySAI-…-linux-x86_64.tar.gz` → `./GrazySAI` · [AppImage](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-x86_64.AppImage) · [Flatpak](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-x86_64.flatpak).
   - **FreeBSD**: ein `.pkg`-Paket oder ein Archiv.
3. **Computer** — Malen. Um eine Zeichnung zu öffnen, ziehen Sie die Datei ins Fenster.

Das Programm aktualisiert sich selbst von GitHub: wenn eine neue Version
erscheint, zeigt die Menüleiste eine ruhige Meldung an. Die Oberfläche spricht
10 Sprachen und wählt Ihre automatisch.

## Was Sie tun können

**Malen**
- Pinsel, die sich wie die von SAI verhalten: Bleistift, Airbrush, Pinsel,
  Aquarell, Marker, Radiergummi. Sie mischen Farbe mit der Leinwand — Mischen,
  Verdünnung, Beharrlichkeit. Ein Stabilisator für glatte Linien.
- Ebenen mit Ordnern, Clipping, Masken, allen 28 Mischmodi, Papierstruktur,
  Ebeneneffekten (Fringe, Binary Color) und Ebenenstilen (Kontur, Schatten,
  Glühen).
- Auswahl (Rechteck, Lasso, Zauberstab), Transformation, Fülleimer, Filter,
  Lineale (Linie, Ellipse), Kurven und Formen auf Linienebenen, Textebenen.
- Eine Bibliothek mit Pinseln und Ihren eigenen Formen und Texturen; Pinsel aus
  SAI 2, Photoshop, Krita und Clip Studio können importiert werden. Die
  **Pinselwerkstatt** (`GrazySAI-Studio`) hilft beim
  Entwerfen von Pinseln und Plugins.

**Animieren**
- Eine Zeitleiste mit Animationsordnern und Animationszellen, Zwiebelschalenansicht, Wiedergabe und
  Export als GIF, APNG, PNG-Frames und MP4.
- **Puppet**-Animation wie in After Effects: heften Sie ein Bild an und ziehen
  Sie es, das ganze Netz folgt. Die Heftpunkte bekommen Schlüssel auf der
  Zeitleiste.

**Mit 3D arbeiten**
- 3D-Ebenen aus glTF-, VRM-, OBJ-, FBX-, PMX- und COLLADA-Modellen, mit Posen,
  Kamera und Umwandlung in Linien zum Nachzeichnen.

**Machen Sie das Fenster zu Ihrem**
- Panels, die wie in Clip Studio andocken («Fenster → Andockbare Bedienfelder»),
  Arbeitsbereiche, Befehlssuche (Ctrl+Shift+P), eine Schnellzugriff-Leiste,
  Ihre eigenen Tastenkürzel und Stiftschaltflächen, automatische Aktionen
  (zeichnen Sie eine Abfolge von Befehlen auf und spielen Sie sie mit einer
  Taste ab).

**Dateien austauschen**
- Liest `.sai`-Dateien von PaintTool SAI 1; liest und schreibt `.sai2` (auch
  ältere SAI-2-Dateien), PSD und PSB mit Ebenen, OpenRaster, PNG, JPEG, WebP,
  TIFF, BMP, TGA und QOI.
- Öffnet Clip-Studio-Paint-`.clip`-Dateien: Rasterebenen und Ordner bleiben
  bearbeitbar; eingebettete 3D-Modelle werden zu versteckten bearbeitbaren
  3D-Ebenen; andere Objekte ohne decodiertes Raster nutzen die eingebettete
  Vorschau. Speichern Sie Bearbeitungen als `.sai2`, PSD oder OpenRaster.
- **GrazySAI Convert** (`GrazySAI-Convert`) rechnet ganze Stapel von Bildern und
  3D-Modellen aus einem Format in ein anderes um, einschließlich eingebetteter
  `.clip`-3D-Modelle in OBJ oder GLB.

**Tablets**: Stiftdruck, Neigung und Drehung funktionieren unter Linux (XInput 2)
und Windows (Windows Ink, WinTab). Ein virtueller Stift und ein virtuelles
Tablett sind für Tests ohne Hardware enthalten.

## Mehr erfahren

- [**Benutzerhandbuch**](../i18n/manual.de.md)
- [**Entwicklungsplan**](../roadmap/ROADMAP.de.md) · [Milestones](https://github.com/grazyping/GrazySAI/milestones)
- Einen Fehler gefunden oder eine Funktion gewünscht? Erstellen Sie ein
  [issue](https://github.com/grazyping/GrazySAI/issues). Am meisten helfen eine
  kurze Beschreibung und, wenn möglich, die Datei, die das Problem zeigt.
- Übersetzungen sind einfache Textdateien in `crates/paint-app/lang/` (siehe unten).

Die technische Dokumentation in `docs/` (Dateiformate, Algorithmen) ist russisch.

## Aus dem Quellcode bauen

```bash
cargo build --release -p paint-app      # Editor: target/release/GrazySAI [file.sai2]
cargo build --release -p paint-studio   # Pinsel-Werkstatt
cargo build --release -p paint-convert  # Konverter
cargo build --release -p paint-cli      # Kommandozeile: Vergleiche, Rendern, .sai2-Inspect
cargo test --workspace --release
```

Windows-Build von Linux: Ziel `x86_64-pc-windows-gnullvm`, Linker llvm-mingw
(Pfad in `.cargo/config.toml` — passen Sie ihn für Ihre Maschine an).

Tests, die die Beispieldateien des Autors verwenden, suchen sie in `~/SAI2`
(oder in `SAI2_SAMPLES`); fehlen die Dateien, werden diese Tests übersprungen.

## Übersetzungen

Jede Sprache ist eine einfache Textdatei `crates/paint-app/lang/<code>.txt` mit
Zeilen `Russischer Quelltext = Übersetzung`; `{0}`, `{1}` sind Werte, die vom
Programm eingesetzt werden. Der Test `every_key_is_translated`
(`cargo test -p paint-app`) prüft, dass jeder Oberflächentext in jeder Datei
eine Übersetzung hat. Korrekturen und neue Sprachen sind als Pull Requests
willkommen.

## Projektstruktur

| Verzeichnis | Was |
|---|---|
| `crates/paint-core` | Pixel, Kacheln, Ebenen, Mischen, Pinsel-Engine, Striche, Vektorformen, Resampling, Animation, Puppet |
| `crates/paint-formats` | `.sai2`, PSD, OpenRaster und Bild-Lesen/-Schreiben; die gemeinsame Formattabelle |
| `crates/paint-app` | Das Editor-Fenster (egui), Übersetzungen in `lang/` |
| `crates/paint-3d` | 3D-Modelle: Lesen, Posen, Rendern, Export nach GLB und OBJ |
| `crates/paint-studio` | Pinsel- und Plugin-Werkstatt |
| `crates/paint-convert` | Stapel-Konverter |
| `crates/paint-cli` | Kommandozeile für Vergleiche mit dem Referenzprogramm |
| `crates/pen-test` | Stift-Ereignis-Protokoll (Windows Ink, WinTab, XInput 2) |
| `crates/virtual-tablet` | Virtuelles Tablett über `/dev/uinput` (Linux) |
| `docs/` | Plan, `.sai2`-Format, die Regeln des Programms in eigenen Worten, Vergleiche, Oberfläche |
| `tools/` | Release, Prüfungen auf einem versteckten Display, virtueller Stift |

## Über Name und Lizenz

Bis Version 0.8.42 hieß GrazySAI **SOsai**. Das finale SOsai-Kompatibilitätsarchiv
verlinkt auf [neue GrazySAI-Releases](https://github.com/grazyping/GrazySAI/releases/latest);
künftige Releases verwenden nur den Namen GrazySAI.

MIT — siehe [LICENSE](../../LICENSE). GrazySAI ist ein unabhängiges Projekt und steht
in keiner Verbindung zu SYSTEMAX Software Development, dem Autor von PaintTool
SAI; die Namen SAI und PaintTool SAI gehören ihrem Eigentümer. Der Code ist von
Grund auf geschrieben, basierend auf dem beobachteten Verhalten des Programms und
seinem Dateiformat; in diesem Repository ist kein PaintTool-SAI-Code enthalten.