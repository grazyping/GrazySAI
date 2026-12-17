# GrazySAI-Plugins: wie man ein eigenes schreibt

[English](36-plugins.en.md) | [Русский](../36-plugins.md) | [Українська](36-plugins.uk.md) | **Deutsch** | [Français](36-plugins.fr.md) | [Español](36-plugins.es.md) | [Português](36-plugins.pt.md) | [日本語](36-plugins.ja.md) | [中文](36-plugins.zh.md) | [한국어](36-plugins.ko.md)

Ein Plugin ist ein kleines Programm in der Sprache **Luau** (eine Lua-Variante), das dem Menü
«Plugins» Befehle hinzufügt und das geöffnete Bild verändert. Schreiben kann man in einem
beliebigen Texteditor; ein Compiler ist nicht nötig.
Beispiele — im Ordner [`plugins/examples/`](../../plugins/examples/).

Am praktischsten ist es, Plugins in der Werkstatt **GrazySAI Studio** zu schreiben (Registerkarte
«Plugin»): dort gibt es Vorlagen, die Prüfung am Beispielbild mit zeilenweisen Fehlern und die
Schaltfläche «Export nach GrazySAI» — das Plugin erscheint sofort im Menü des geöffneten Bildes.
Unten — wie man dasselbe von Hand macht.

## Android · 1.5.1

Der Plugin-Browser importiert und exportiert Dateien über die Android-Dateiauswahl (SAF). Über die interne Zwischenablage können Sie Dateien zwischen Ordnern kopieren. Exportieren Sie wichtige Dateien, bevor Sie den privaten App-Cache leeren.

## Das erste Plugin in 10 Minuten

1. Erstellen Sie einen Ordner mit zwei Dateien.

   `plugin.txt`:

   ```
   id=myname.brighten
   name=Aufhellen
   version=1.0
   author=Ich
   description=Macht die Ebene heller.
   api=1
   command.0.menu=Meine/Aufhellen
   command.0.function=brighten
   command.0.param.0=amount slider 0 100 1 30 Wie stark, %
   ```

   `main.lua`:

   ```lua
   function brighten(p)
     local k = p.amount / 100
     canvas.map(function(r, g, b, a)
       return r + (255 - r) * k, g + (255 - g) * k, b + (255 - b) * k
     end)
   end
   ```

2. Packen Sie beide Dateien in eine zip-Datei (ohne Ordner darin) und benennen Sie sie in
   `aufhellen.gsplugin` um.
3. In GrazySAI: «Datei → Öffnen» diese Datei (oder per Drag-and-drop ins Fenster ziehen) →
   «Installieren».
4. «Plugins → Meine → Aufhellen» — es öffnet sich ein Fenster mit dem Schieberegler «Wie stark, %»,
   dann «OK».

Ein Fehler im Code wird in der Statusleiste und im Fenster «Plugins → Plugins verwalten…» mit der
Zeilennummer angezeigt, zum Beispiel `myname.brighten/main.lua:3: attempt to index nil`.

## `plugin.txt`

Text zeilenweise `schlüssel=wert`; Zeilen, die mit `#` beginnen, sind Erklärungen.

| Schlüssel | Was es ist |
|---|---|
| `id` | Name des Plugins in lateinischen Buchstaben, Ziffern und `._-`, besser «autor.plugin»; danach wird das Plugin bei neuer Version ersetzt |
| `name`, `version`, `author`, `description` | werden bei der Installation und im Fenster «Plugins» angezeigt |
| `api` | API-Version (derzeit `1`); ein Plugin mit höherer Version startet das alte Programm nicht |
| `command.N.menu` | Pfad im Menü «Plugins»: `Untermenü/Befehl` (Befehle verschiedener Plugins mit demselben Untermenü — gemeinsam) |
| `command.N.function` | Name der Funktion in `main.lua`, die beim Befehl ausgeführt wird |
| `command.N.param.M` | Feld im Parameterfenster (siehe unten); ohne Felder wird der Befehl sofort ausgeführt |

Befehle werden ab 0 durchnummeriert (bis 64), Felder ebenfalls ab 0 (bis 32).

Felder:

| Art | Eintrag | Wert in der Funktion |
|---|---|---|
| Schieberegler | `id slider min max schritt standard Beschriftung` | Zahl (Schritt 1 — ganzzahlig) |
| Kontrollkästchen | `id check 0_oder_1 Beschriftung` | `0` oder `1` |
| Auswahl | `id choice nummer Option1\|Option2\|… Beschriftung` | Optionsnummer ab 0 |

Die Funktion erhält eine Tabelle mit Werten: `p.amount`, `p.mode` …

## API

Das Plugin sieht nur diese Funktionen und den sicheren Teil der Luau-Standardbibliothek (`math`,
`string`, `table`, `utf8`, `bit32`). Farben — Zahlen 0..255, ohne Vormultiplikation mit der
Transparenz; Koordinaten — Pixel der Leinwand, (0, 0) — die linke obere Ecke.

| Funktion | Was sie tut |
|---|---|
| `canvas.width()`, `canvas.height()` | Größe der Leinwand |
| `canvas.get(x, y)` → `r, g, b, a` | Punkt der aktuellen Ebene (außerhalb — 0, 0, 0, 0) |
| `canvas.set(x, y, r, g, b[, a])` | Punkt setzen (a standardmäßig 255); gebrochene Werte werden gerundet, Überflüssiges auf 0..255 beschnitten |
| `canvas.map(f[, x0, y0, x1, y1])` | für jeden Punkt des Rahmens `f(r, g, b, a, x, y)` aufrufen und zurückschreiben, was sie zurückgibt (`r, g, b[, a]`); Rahmen standardmäßig — Auswahl, ohne sie — die ganze Leinwand. Schneller als `get`/`set` einzeln |
| `canvas.selection()` → `x0, y0, x1, y1` oder `nil` | Rahmen der Auswahl (rechte und untere Grenze nicht enthalten) |
| `canvas.selected(x, y)` → 0..1 | wie stark der Punkt ausgewählt ist (ohne Auswahl — 1) |
| `canvas.bounds()` → `x0, y0, x1, y1` oder `nil` | Rahmen der nicht leeren Punkte der Ebene |
| `canvas.new_layer([name])` | neue Ebene über der aktuellen; danach arbeiten `get`/`set`/`map` damit |
| `color.get()` → `r, g, b` | Hauptfarbe |
| `color.set(r, g, b)` | Hauptfarbe ändern |
| `log(…)` | Zeile im Protokoll des Fensters «Plugins» (bis 1000 Zeilen pro Lauf) |

Das Plugin arbeitet mit der aktuellen Ebene, wenn es eine gewöhnliche Ebene ist (kein Ordner und
keine Konturebene).

## Eigene Pinseldynamik

Ein Plugin kann den Pinseln eine eigene Dynamik geben — eine Funktion, die für jeden Abdruck des
Pinselstrichs aufgerufen wird. In `plugin.txt`:

```
dynamics.0.name=Zittern
dynamics.0.function=jitter
```

In `main.lua`:

```lua
function jitter(i)
  return { size = 0.6 + i.random * 0.6, angle = (i.random2 - 0.5) * 120, scatter = (i.random - 0.5) * 0.8 }
end
```

| Eingang (`i.…`) | Was es ist |
|---|---|
| `pressure` | Druck 0..1 |
| `speed` | Weg der Stiftspitze pro Eingabereignis, px |
| `direction` | Richtung des Pinselstrichs 0..1 (0 — rechts, 0,25 — unten) |
| `distance` | Weg vom Anfang des Pinselstrichs, px |
| `random`, `random2` | zwei Zufallszahlen 0..1 pro Abdruck (der Pinselstrich wiederholt sich gleich) |

| Ausgang | Was es ist |
|---|---|
| `size`, `density`, `ratio` | Multiplikatoren für Größe, Dichte und Dicke des Abdrucks |
| `angle` | Drehung des Abdrucks, Grad |
| `scatter` | Verschiebung quer zum Pinselstrich in Diameteranteilen (mit Vorzeichen) |

Was in der Antwort fehlt — wird nicht geändert. Dynamik wählen: Pinselleinstellungen → «Dynamik» →
«Aus Plugin» (im Zeichenprogramm und in der Werkstatt); die Auswahl wird im Pinsel gespeichert
(`dyn_plugin=id/name` in `brush.txt`) und arbeitet über den Verknüpfungen «Eingang → Kurve →
Parameter». Im Paket können nur Dynamiken sein, ohne Befehle. Der Aufruf kostet Anteile einer
Mikrosekunde; pro Pinselstrich — eine eigene Sandbox-Instanz (bis 10 s und 64 MB); nach einem Fehler
wird die Dynamik bis zum Ende des Pinselstrichs ausgeschaltet, der Fehler — in der Statusleiste und
im Protokoll.

## Was ein Plugin nicht darf

Der Code wird in einer Sandbox ausgeführt:

- kein Zugriff auf Dateien, Netzwerk, System, andere Programme (`io`, `os`, `debug`, `require`,
  `dofile`, `load` fehlen);
- gemeinsame Tabellen (`math`, `string` …) nur schreibgeschützt;
- Speicher — bis 256 MB, Zeit — bis 60 Sekunden, dann wird das Plugin angehalten;
- jeder Lauf — von neuem: das Plugin speichert nichts zwischen Läufen.

Alles, was das Plugin mit dem Bild gemacht hat, wird widerrufen («Bearbeiten → Rückgängig»):
Änderungen jeder Ebene — in einem Schritt, eine neue Ebene — in einem weiteren.

## Geschwindigkeit

Luau ist eine Interpretiersprache: etwa eine Million Punkte pro Sekunde über `canvas.map`. Für
Filter auf der ganzen großen Leinwand sind das Sekunden; schwere Filter werden in WebAssembly
geschrieben (unten).

## Filter in WebAssembly

Für die Arbeit mit jedem Punkt (Unschärfen, Faltungen, eigene Effekte) kann ein Befehl ein
WebAssembly-Modul sein — es wird aus Rust, C, Zig und anderen Sprachen gebaut. Das Programm
schneidet den Bereich (Auswahl oder ganze Leinwand) in Kacheln 256×256, verarbeitet sie
gleichzeitig in mehreren Threads und mischt das Ergebnis mit dem Original entsprechend der Auswahl.
Beispiel mit Quellcode in Rust — [`plugins/examples/wasm-blur/`](../../plugins/examples/wasm-blur/)
(Unschärfe 1200×900 — etwa 0,2 s).

In `plugin.txt`:

```
command.0.menu=Meine/Weichzeichnen
command.0.function=blur        # Name der Funktion im Modul
command.0.wasm=filter.wasm     # Datei des Moduls im Paket
command.0.margin=32            # Ränder um die Kachel (benachbarte Punkte), 0..64
command.0.param.0=radius slider 1 32 1 6 Radius, px
```

Das Modul exportiert:

| Export | Was es tut |
|---|---|
| `memory` | Speicher des Moduls |
| `gs_alloc(bytes: u32) -> u32` | Speicher zuweisen; das Programm ruft einmal pro Thread auf und legt die Kachel und die Parameter dort hinein |
| `name(pixels: u32, width: u32, height: u32, params: u32, count: u32)` | die Kachel an Ort und Stelle verarbeiten: RGBA mit je 8 Bit ohne Vormultiplikation, zeilenweise; Parameter — ein f64-Array in der Reihenfolge der Befehlfelder |

Die Kachel kommt mit Rändern (`margin`) von allen Seiten, wo sie auf der Leinwand vorhanden sind;
zurückgenommen wird nur der innere Teil — daher gibt der Filter mit Nachbarn keine Nähte. Das Modul
sollte keine Importe haben (keinerlei Funktionen des Programms, Dateien und Netzwerk), Speicher —
bis 256 MB, die Anzahl der Schritte pro Kachel ist begrenzt: ein Modul, das in eine Schleife gerät,
wird angehalten.

Bau des Beispiels in Rust:

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/gs_blur.wasm filter.wasm
```

In der Werkstatt: Registerkarte «Plugin» → «Hinzufügen: .wasm…» (oder die Datei `.wasm` ins Fenster
ziehen) — das Modul gelangt beim Speichern und Exportieren ins Paket; «▶ Am Beispielbild testen»
funktioniert auch für Filter in WebAssembly.

## Prüfung und Aktualisierung

- Plugins liegen im Einstellungsordner, `plugins/` (Schaltfläche «Plugins → Plugin-Ordner öffnen»).
- Ein Paket aus dem Ordner `plugins/dev/` ersetzt das installierte mit derselben `id` und wird live
  übernommen, wenn die Markierungsdatei `plugins/dev/.changed` sich ändert; so wird mit dem Plugin
  die Werkstatt GrazySAI Studio arbeiten.
- Neue Version: erhöhen Sie `version` und installieren Sie das Paket noch einmal — es ersetzt das
  vorherige.