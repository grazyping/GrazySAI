# Eigene GrazySAI-Pinsel: erstellen und teilen

[English](37-brushes-guide.en.md) | [Русский](../37-brushes-guide.md) | [Українська](37-brushes-guide.uk.md) | **Deutsch** | [Français](37-brushes-guide.fr.md) | [Español](37-brushes-guide.es.md) | [Português](37-brushes-guide.pt.md) | [日本語](37-brushes-guide.ja.md) | [中文](37-brushes-guide.zh.md) | [한국어](37-brushes-guide.ko.md)

Ein Pinsel ist eine `.gsbrush`-Datei (ein Pinsel) oder `.gsbrushes` (ein Satz). Am einfachsten
erstellt man ihn in der Werkstatt **GrazySAI Studio**, die mit GrazySAI geliefert wird
(`GrazySAI-Studio`, unter Windows `GrazySAI-Studio.exe`). Dateiaufbau —
[docs/35-gsbrush-format.md](../35-gsbrush-format.md).

## In 5 Minuten

1. Öffne GrazySAI und GrazySAI Studio gleichzeitig.
2. In der Werkstatt, Reiter «Pinsel»: «Neu» → eine Art (Bleistift, Pinsel, Aquarell…), ein Name.
3. «Spitze» → «Erstellen: Sprühstrahl» (oder «Bild hinzufügen…» für ein eigenes Bild).
4. «Dynamik» → «+ Verknüpfung…» → «Zufall → Streuung», den rechten Punkt der Kurve anheben.
5. Den Beispielstrich beobachten — er wird bei jeder Änderung neu gezeichnet; man kann auf dem
   Teststreifen malen.
6. **«Nach GrazySAI exportieren»** — der Pinsel erscheint am Ende des Rasters des Malprogramms,
   beschriftet «Studio». Damit malen, zurück in die Werkstatt, anpassen, erneut «Exportieren» — der
   Pinsel wird ersetzt.
7. Fertig — «Speichern unter…» (`.gsbrush`) und die Datei senden. Der Empfänger öffnet sie mit
   «Datei → Öffnen» oder zieht sie auf das GrazySAI-Fenster.

## Woraus ein Pinsel besteht

| Abschnitt | Was es gibt |
|---|---|
| Art | Verhalten: Bleistift — gleichmäßige Deckung; Pinsel und Aquarell — Mischen mit der Leinwand; Radiergummi |
| Größe und Dichte | Durchmesser, Deckkraft, Druck darauf; Härte der Kante; Abstand der Punkte |
| Mischen | für Pinsel, Aquarell, Marker: wie viel Leinwandfarbe und Transparenz aufgenommen wird |
| Spitze | ein Kreis oder ein Bild; «Rotieren», «Stärke» (stauchen), «entlang des Strichs» (mit dem Strich drehen), eine Bildserie «zufällig» |
| Textur | ein Muster, das Farbe zurückhält (seine dunklen Teile) |
| Dynamik | «Eingang → Kurve → Parameter»-Verknüpfungen: Druck, Geschwindigkeit, Richtung, Entfernung, Zufall → Größe, Dichte, Rotation, Stärke, Streuung |
| Aus Plugin | eigene Dynamik, geschrieben in Luau (docs/36-plugins.en.md) |

## Rezepte

| Pinsel | Wie |
|---|---|
| Kalligraphiestift | kreisförmige Spitze, Stärke 20 %, Rotation 45° |
| Stift, der am Ende ausläuft | «Entfernung → Größe» mit einer nach rechts fallenden Kurve; Skalierung 300–600 px |
| Sprühstrahl | «Sprühstrahl»-Spitze, Abstand 0.5–1; «Zufall → Streuung» und «Zufall → Rotieren» |
| Kreide | «Kreide»-Spitze, «Zufall → Rotieren», Dichte 70 % |
| Trockener Pinsel | Art «Pinsel», eine Textur, «Geschwindigkeit → Dichte» mit fallender Kurve |
| Stempel-Muster | eigenes Bild, Abstand 1.2–2 (Punkte verschmelzen nicht) |

## Bilder für die Spitze

- PNG mit Transparenz: Farbe ist der deckende Teil; ohne Transparenz: Farbe ist der dunkle Teil.
- GIMP-Pinsel (`.gbr`, `.gih` — ein Satz), Photoshop (`.abr`) sowie Spitzen aus Krita- und Clip
  Studio Paint-Pinseln funktionieren auch (einfach in GrazySAI öffnen).
- Die längere Seite des Bildes wird auf 512 px verkleinert — ein Pinsel braucht nicht mehr.

## Teilen

Eine Pinseldatei ist eine gewöhnliche zip-Datei: senden Sie sie, stellen Sie sie auf eine Website oder
in ein Repository. Sie enthält nur Einstellungen und Bilder; das Programm prüft sie beim Öffnen
(Größen, Namen ohne Pfade). Einen gemeinsamen Pinselkatalog gibt es noch nicht; wenn es ihn gibt,
wird es ein offenes Repository mit einer Dateiliste sein.