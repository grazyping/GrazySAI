# Graphische Tablets

[English](42-tablets.en.md) | [Русский](../42-tablets.md) | [Українська](42-tablets.uk.md) | **Deutsch** | [Français](42-tablets.fr.md) | [Español](42-tablets.es.md) | [Português](42-tablets.pt.md) | [日本語](42-tablets.ja.md) | [中文](42-tablets.zh.md) | [한국어](42-tablets.ko.md)

Wie GrazySAI den Stift bekommt und was der Treiber liefern muss. Zusammengestellt nach der
Dokumentation der Hersteller, dem Linux-Kernel und Nutzer-Diskussionen (Oktober 2026).

## Woher die Programme den Stift nimmt

| System | Methode | Gibt | Wie man einschaltet |
|---|---|---|---|
| Windows | **WinTab** (`Wintab32.dll` installiert der Treiber) | Druck, Neigung, Drehung, das rückwärtige Ende des Stifts | «Einstellungen → Windows: Stift über WinTab» (vorerst standardmäßig deaktiviert: an einem echten Tablett noch nicht geprüft — schreiben Sie, ob es bei Ihnen funktioniert) |
| Windows | **Windows Ink** (System) | Druck | standardmäßig; im Treiber ein Häkchen «Windows Ink» |
| Linux, X11 und XWayland | **XInput 2** | Druck, Neigung, Drehung, das rückwärtige Ende des Stifts | nichts zu tun |
| Linux, Wayland direkt | `zwp_tablet_v2` | — | noch nicht: das Fenster öffnet sich über XWayland |
| FreeBSD | XInput 2 (wie Linux) | Druck, Neigung | siehe das Thema «Systeme» (43-systems.de.md) |

Wenn beide Windows-Wege funktionieren, wird WinTab genommen, solange davon Pakete kommen; ohne sie —
Windows Ink. In der Statusleiste sieht man, woher der Druck gerade kommt: «Stift (WinTab)»,
«Stift (Windows Ink)», «Stift (XInput 2)» oder «Maus».

Neigung und Drehung fließen in die Pinsel-Dynamik: die Eingänge «Stiftneigung», «Wohin der Stift
geneigt ist», «Stiftdrehung» (Pinsel-Panel → «Dynamik»).

Über der Leinwand wird der Systemzeiger verborgen, wenn der Pinselgrößen-Kreis oder der Punkt-Zeiger
eingeschaltet ist: der vom Programm gezeichnete Zeiger bleibt auch bei der Arbeit mit dem Tablett
über XInput 2 sichtbar.

## Marken und Treiber

| Marke | Linien | Windows: WinTab / Ink | Linux |
|---|---|---|---|
| Wacom | One, Intuos, Intuos Pro, Cintiq, Cintiq Pro, Movink | beide (WinTab ist bei Wacom heimisch) | Kernel-Treiber `wacom` und `xf86-input-wacom` / libinput |
| XP-Pen | Deco, Deco Pro, Artist, Artist Pro, Innovator | beide; Ink ist ein Häkchen im Treiber | `hid-uclogic` im Kernel (UGEE-v2-Modelle, Artist 24 Pro seit 6.19) und der eigene XP-Pen-Treiber |
| Huion | Inspiroy, Kamvas, Kamvas Pro | beide; Huion rät, den Treiber-Modus an den Programm-Modus anzupassen | `hid-uclogic` / DIGImend und der eigene Huion-Treiber |
| Gaomon | S, M, PD | beide | `hid-uclogic` (viele Modelle teilen sich die Huion-Controller) |
| UGEE | M, S, U, Ugee 2150 | beide | `hid-uclogic` (Linux 5.1 und später) |
| Veikk | A, VK, Studio | beide | der eigene Veikk-Treiber; teilweise im Kernel |
| Xencelabs | Pen Tablet, Pen Display | beide | der eigene Xencelabs-Treiber |
| Parblo, Artisul, Simbans, BOSTO | verschiedene | meist beide | meistens `hid-uclogic` oder generisches HID |

Windows-Tipp: wenn kein Druck da ist, schalten Sie im Treiber «Windows Ink» (ein/aus) und starten Sie
Treiber und GrazySAI neu; in GrazySAI lässt sich WinTab in den Einstellungen ausschalten.

## Was die Treiber installieren (an den Treibern selbst geprüft, Oktober 2026)

Die offiziellen Linux-Treiber wurden heruntergeladen und zerlegt: XP-Pen 4.0.15, Huion 15.0.0.162,
UGEE 4.3.4, Veikk 3.5.10, Xencelabs 1.3.0 (der Gaomon-16.0.0.49-Link lieferte keine Datei). Alle lesen
das Tablett selbst und erzeugen über `/dev/uinput` einen virtuellen Stift; in X11 heißen seine Achsen
«Abs Pressure», «Abs Tilt X», «Abs Tilt Y» — genau die, die GrazySAI liest. Also kommen Druck und
Neigung mit dem Hersteller-Treiber und ohne ihn (Kernel-Treiber `wacom` / `hid-uclogic`) gleich.

Windows: der XP-Pen-4.0.19-Treiber wurde auf dem Test-PC installiert — er legt `Wintab32.dll` ab;
GrazySAI mit eingeschaltetem WinTab lädt sie und meldet ohne angeschlossenes Tablett «WinTab ist da,
aber kein Tablett gefunden — Windows Ink».

Ohne Start entpackte Windows-Treiber: Wacom 6.4.12-3, Gaomon 16.0.0.194, XP-Pen 4.0.19. Bei Wacom und
Gaomon gibt die `Wintab32.dll` (x86 und x64; bei Wacom auch ARM64) alle Funktionen her, die GrazySAI
aufruft, einschließlich `WTInfoW` und `WTOpenW`; im XP-Pen-4.0.19-Installer ist die Bibliothek tiefer
verpackt und wurde nur auf dem Test-PC gelesen. Der Gaomon-Treiber hält eine Programmliste in
`WintabMapMode.ini` (SAI und SAI2 sind dort, GrazySAI nicht — es gilt der Standardmodus). Die
Neigungseinheiten gibt der Treiber vor, deshalb bezieht GrazySAI sie jetzt aus `DVC_ORIENTATION` statt
sie als Zehntelgrade anzunehmen; das rückwärtige Ende des Stifts wird auch über `TPS_INVERT` erkannt.
Nichts davon wurde mit einem echten Tablett unter Windows geprüft. Der Huion-Windows-Treiber wurde
nicht heruntergeladen: die Seite liefert keine direkten Links.

Wacom: der X11-Treiber `xf86-input-wacom` 1.2.3 (an den Quellen geprüft) beschriftet die Achsen
genauso — «Abs Pressure», «Abs Tilt X/Y», und die Drehung des Art Pen sowie das Rad als «Abs Rotation Z»
und «Abs Wheel», die GrazySAI ebenfalls liest. Die Windows-Treiber von Wacom, Huion und Gaomon lassen
sich nur von Modellauswahl-Seiten herunterladen; es gibt keine direkten Links, also wurden sie nicht
analysiert.

## Geprüfte Modelle

| Modell | System | Methode | Was geprüft wurde |
|---|---|---|---|
| XP-Pen Artist 24 Pro | Linux (X11, XWayland) | XInput 2 | Druck, das rückwärtige Ende des Stifts |
| Virtueller Stift (`PAINT_VIRTUAL_PEN`) | Linux, Windows (Wine) | Windows Ink | Druck, Antippen, Radiergummi |
| — | Windows unter Wine, ohne Tablett | WinTab | startet; ohne Tablett bleibt es bei Windows Ink; WinTab wurde noch nicht an einem echten Tablett geprüft |

Andere Modelle — aus Rückmeldungen: schreiben Sie in [Issues](https://github.com/grazyping/GrazySAI/issues),
welches Modell und was die Statusleiste anzeigt.

## Quellen

- Huion: [Druck funktioniert nicht in einem Programm](https://support.huion.com/en/support/solutions/articles/44002618549), [V15-Treiber-Einstellungen](https://support.huion.com/en/support/solutions/articles/44002356041)
- Krita: [WinTab und Windows Ink](https://krita-artists.org/t/difference-between-wintab-and-windows-ink-input/12781)
- Linux-Kernel: [XP-Pen Artist 24 Pro in 6.19](https://www.phoronix.com/news/Linux-6.19-XP-PEN-Artist-24-Pro), [UC-Logic-Ergänzungen in 5.1](https://www.phoronix.com/news/Linux-5.1-UC-Logic-Additions), [XP-Pen Deco L](https://www.phoronix.com/news/Linux-5.20-XP-PEN-Deco-L), [DIGImend](https://github.com/DIGImend/digimend-kernel-drivers/releases)