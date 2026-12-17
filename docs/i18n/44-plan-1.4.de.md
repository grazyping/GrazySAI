# 1.4.0-Plan — aus Clip Studio Paint

[English](44-plan-1.4.en.md) | [Русский](../44-plan-1.4.md) | [Українська](44-plan-1.4.uk.md) | **Deutsch** | [Français](44-plan-1.4.fr.md) | [Español](44-plan-1.4.es.md) | [Português](44-plan-1.4.pt.md) | [日本語](44-plan-1.4.ja.md) | [中文](44-plan-1.4.zh.md) | [한국어](44-plan-1.4.ko.md)

Informationen vor der Arbeit (Oktober 2026): wie es in Clip Studio Paint (CSP) und anderen
Programmen gemacht ist, was GrazySAI schon hat, wie es zu machen ist. Für diesen Abschnitt
gibt es noch keinen Code.

## 1. Auto Actions

**In CSP** gibt es die Palette «Auto Actions» (Fenster): Aufnahmeknopf, Schritte, Stopp;
Start per Doppelklick oder «Start», man kann bei einem gewählten Schritt beginnen. Die
Schritte lassen sich bearbeiten: kopieren, umstellen, löschen, per Häkchen abschalten. Die
Aktionen sind in Sätzen gesammelt (wie Ordner), die Sätze werden über Clip Studio Assets
geteilt. Aufgenommen werden Befehle aus Menüs und Dialogen (Filter, Ebenen, Auswahl,
Transformation); Malen auf der Leinwand, Werkzeugwechsel, Rückgängig und Umstellen von Ebenen
werden nicht aufgenommen. Ähnlich sind die «Aktionen» (Actions) in Photoshop.

**Bei uns:** die Prozessaufzeichnung (`.gsrec`) schreibt jeden Zeichenschritt für Videos, aber
keine Befehle; Lua-Plugins rufen Programmbefehle auf.

**Wie zu machen:** jeder Menübefehl bekommt einen eigenen Namen und Parameter (dieselben, die
Plugins sehen); eine Aufnahme ist eine Liste «Befehl + Dialogparameter» in einer Satdatei
(Text, wie `.gsbrush`); eine Aktionen-Palette mit Sätzen, Häkchen, «Start ab gewähltem»; eine
Aktion ist ein Verlaufseintrag (Rückgängig als Ganzes). Der Austausch — über eine Satdatei.

## 2. Ebenenstile und Gradient Map

**In CSP:** «Layer Property»: **Kante** (eine durchgehende Linie angegebener Dicke und
Farbe oder ein «Aquarellrand»), **Ton** (Rasterpunkte), **Ebenenfarbe** (Umfärbung in eine
Farbe); bei Vektorebenen und Ordnern dasselbe. **Gradient Map** ist eine Korrekturebene: die
Farben der unteren Ebenen werden nach Helligkeit auf einen Gradienten abgebildet (Knoten —
Farben von dunkel nach hell); es gibt Gradientsätze, Bearbeitung per Doppelklick, eine
Ebenen-Maske; dasselbe in «Bearbeiten» — sofort und endgültig. In Photoshop gibt es
«Ebenenstile» (Kontur, Schatten, innerer Schatten, Leuchten, Prägung, Farb-/Gradienten-
Überlagerung) und eine Füllebene «Gradient Map».

**Bei uns:** «Ebeneneffekte» wie in SAI (Textur und Effekt), Masken, Mischmodi, Filter «Ton
und Sättigung», «Helligkeit und Kontrast»; Korrekturebenen gibt es nicht.

**Wie zu machen:** Korrekturebenen (eine neue Ebenenart: Parameter statt Pixel, wirkt auf alles
darunter im eigenen Ordner) — Gradient Map, Tonwertkurven, Kurven, Ton/Sättigung; Ebenenstile —
eine Liste von Effekten auf einer Ebene, die beim Zusammensetzen berechnet werden: Kante,
Schatten, Leuchten, Farb-Überlagerung, Ton. In `.sai2` von SAI 2017 gibt es das nicht — in
eigenem Block speichern (wie die 3D-Ebene), und in die Ebene selbst das fertige Bild schreiben,
damit SAI das Ergebnis sieht. PSD: Ebenenstile und Gradient Map sind native PSD-Blöcke (`lfx2`,
`grdm`), lesbar und schreibbar.

## 3. Übertrag aus anderen Programmen (3D)

**In CSP** werden unterstützt: eigene Formate `cs3c`, `cs3o`, `cs3s`, auch FBX, 6KT, 6KH
(Shade), LWO, LWS (LightWave), OBJ, GLB, glTF, VRM. **Cinema 4D** gibt sein Format `.c4d`
nicht nach außen, aber es speichert FBX, glTF, Alembic, COLLADA (1.4/1.5), OBJ und USD — der
Weg aus C4D zu uns: **FBX oder glTF**. Dasselbe gilt für Blender, Maya, 3ds Max, Houdini,
ZBrush, Daz Studio, VRoid, MMD (PMX über Blender).

**Bei uns:** glTF/GLB und OBJ (Skelett, Posen, Morphs, Texturen); in 1.4.0 kommen FBX (ufbx),
VRM, PMX und COLLADA hinzu.

**Was hinzukommt (nach Nützlichkeit):**
1. **FBX** — das wichtigste Austauschformat (C4D, Maya, Max, Mixamo, Daz). Leser: die
   Bibliothek ufbx (C, ein Dateipaar, Lizenz MIT/Gemeinfreiheit; es gibt eine Rust-Bindung
   `ufbx`).
2. **VRM** — glTF mit Erweiterungen (VRoid, Avatare): das Skelett wird schon gelesen, die
   VRM-Knochennamen, Gesichtsausdrücke (Blend Shapes), MToon-Materialien — vereinfacht
   hinzufügen.
3. **COLLADA (`.dae`)** — XML, alte Pakete und SketchUp.
4. **USD/USDZ**, **Alembic** — schwere Bibliotheken (C++), meist für Animation und Cache;
   zurückstellen; zum glTF-Export raten.
5. **PMX** (MikuMikuDance) — ein einfaches Binärformat, viele Charaktermodelle.

## 4. Eigene Oberflächeinstellung

**In CSP:** «Command Bar» (Symbole für Menübefehle und Werkzeuge), «Quick Access» (mehrere
Sätze, mit Beschriftungen, verschiebbar), Arbeitsbereiche (Palettenanordnung wird gespeichert
und gewechselt), eigene Tastenkürzel für alles (mit Konflikten), «Modifiziertasten» (was
Shift/Strg/Alt/Leertaste in jedem Werkzeug tun), Einstellung der Seitentasten des Tablets.
**Krita:** Andockpanele (Dockers) in beliebiger Reihenfolge, als Arbeitsbereiche gespeichert,
Werkzeugleisten per Rechtsklick bearbeitet (Reihenfolge, Beschriftungen, Symbolgröße), Suche
nach Befehlen, zwei Kürzel pro Befehl, «Leinwandeingabe» (Stift- und Mausbewegungen).
**Photoshop:** Arbeitsbereiche, eigenes Menü (Punkte ausblenden, einfärben), eigene
Werkzeugleiste.

**Bei uns:** «Tastenkürzel…» (eigene Kürzel), Paneelanordnung (links/rechts, einzelne Paneele),
UI-Skalierung, dunkles Design, Lua-Plugins.

**Wie zu machen:** Arbeitsbereiche (Name → Anordnung und Sichtbarkeit der Paneele, Maßstab,
Thema); ein «Quick Access»-Paneel mit beliebigen Befehlen (die Phosphor-Symbole aus den Menüs)
und mehreren Sätzen; Suche nach Befehlen (wie Strg+Umschalt+P); Einstellung der Leinwandgesten
(Was Leertaste, rechte Taste, Stiftknöpfe tun); Stiftknöpfe und Tablet-Tasten — Befehlen
zuordnen (aus dem Abschnitt «Tablets»).

## Quellen

- CSP: [Auto Actions](https://help.clip-studio.com/en-us/manual_en/720_preferences/Auto_Actions.htm), [Layer Property](https://help.clip-studio.com/en-us/manual_en/180_layers/Layer_properties.htm), [Gradient Map](https://www.clip-studio.com/site/gd_en/csp/userguide/csp_userguide/500_menu/500_menu_layer_shikichou_gradation.htm), [3D-Import](https://help.clip-studio.com/en-us/manual_en/660_3d/Importing_3D_Files.htm), [Arbeitsbereich](https://tips.clip-studio.com/en-us/articles/4626), [Tastenkürzel](https://tips.clip-studio.com/en-us/articles/5167)
- Cinema 4D: [Austauschformate](https://help.maxon.net/c4d/en-us/)
- FBX: [ufbx für Rust](https://docs.rs/crate/ufbx/0.11.0)
- Krita: [Navigation und Einstellung](https://docs.krita.org/Navigation)