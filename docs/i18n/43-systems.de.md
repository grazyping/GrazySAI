# Systeme

[English](43-systems.en.md) | [Русский](../43-systems.md) | [Українська](43-systems.uk.md) | **Deutsch** | [Français](43-systems.fr.md) | [Español](43-systems.es.md) | [Português](43-systems.pt.md) | [日本語](43-systems.ja.md) | [中文](43-systems.zh.md) | [한국어](43-systems.ko.md)

Wo GrazySAI läuft, wie es gebaut wird und was geprüft wurde (Oktober 2026).

## Android 10+ (ARM64) · 1.5.1

[`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)

Öffnen Sie die Datei auf dem Gerät und bestätigen Sie die Installation. Öffnen und speichern Sie Zeichnungen über die Systemdateiauswahl.

Tippen Sie mit zwei Fingern, um eine Aktion rückgängig zu machen, oder mit drei, um sie zu wiederholen. Langes Drücken auf die Leinwand öffnet die Schnellpalette. Beim Zeichnen mit dem Stift können Sie die Fingereingabe zum Zeichnen in den Einstellungen deaktivieren.

## Zusammenfassung

| System | Build | Geprüft |
|---|---|---|
| Linux x86_64 (X11, Wayland über XWayland) | main, `cargo build --release` | Entwicklermaschine (KDE Plasma), versteckter Xvfb-Bildschirm |
| Windows 10 und 11 x86_64 | main, Ziel `x86_64-pc-windows-gnullvm` | echtes Windows 11, Wine |
| Windows 7, 8, 8.1 x86_64 | separat, `tools/build-win7.sh` | Wine im Windows-7-Modus (nicht auf echtem Windows 7) |
| FreeBSD 15 x86_64 | separat, `tools/build-freebsd.sh` (auf Linux) | FreeBSD-15.1-Virtualmaschine, Xvfb: Fenster, Menüs, ein Strich |
| Windows Vista und XP | keine | siehe „Windows XP und Vista“ |

## Linux: Desktops und Window Manager

Das Programm ist ein gewöhnliches X11-Fenster (in einer Wayland-Sitzung — über XWayland: nur so
kommt der Stift mit Druck). Separate Fenster (Floating Views, Pinsel-Bibliothek, Panels) sind Systemfenster.

Geprüft auf einem versteckten Bildschirm (`tools/wm-check.sh`: Fenster, Menü, Tasten): Openbox (Basis von LXDE und
LXQt), Fluxbox, IceWM, i3, bspwm, Metacity (GNOME Flashback). KDE Plasma ist die Entwicklermaschine
(X11 und Wayland). GNOME (Mutter), Xfce (xfwm4), Cinnamon (Muffin), MATE (Marco), awesome,
Sway und Hyprland konnten ohne vollständige Sitzung nicht gestartet werden — Rückmeldungen willkommen; auf
Wayland-Compositors läuft das Programm über XWayland.

## FreeBSD

Gebaut auf Linux: Ziel `x86_64-unknown-freebsd`, clang und lld von llvm-mingw, das FreeBSD-15.1-
`base.txz` als sysroot. Der Stift kommt über XInput 2, wie auf Linux (das `xdg`-cfg in `build.rs`:
Linux und FreeBSD sind freedesktop-Desktops). Packete nötig: `xorg` (oder `xorg-vfbserver` für
Prüfungen), `mesa-dri`, `mesa-libs`, `libxkbcommon`.

Installation: das Paket aus dem Release — `pkg add grazysai-VERSION.pkg` (`pkg` zieht Mesa und die
X11-Bibliotheken selbst hinzu), oder das Archiv `freebsd-x86_64.tar.gz`. Das Paket wird von
`tools/freebsd/mkpkg.sh` gebaut (`pkg create` in einer FreeBSD-Virtualmaschine).

## Windows 7, 8 und 8.1

Die Rust-Standardbibliothek benötigt seit 1.78 Windows 10. Für Windows 7 — das
Ziel `x86_64-win7-windows-gnu` (tier 3): nightly Rust und `-Zbuild-std`. Dazu:

- in der Importtabelle wird `combase.dll` zu `ole32.dll` (wo `CoTaskMemFree` unter Windows
  7 lebt), und `PathCchStripPrefix` (vor Windows 8 fehlend, von der Zwischenablage benutzt) kommt aus einem winzigen
  `gspathcch.dll`, das neben dem Programm abgelegt wird;
- die Universal C Runtime wird benötigt (Update KB2999226; normalerweise vorhanden auf einem aktualisierten Windows 7
  SP1) und ein Grafiktreiber mit OpenGL 2.0 oder neuer.

Der eingebaute Updater („Hilfe → Nach Updates suchen“) benutzt das systemweite `curl` und `tar`: Windows 7/8
und FreeBSD fehlen sie standardmäßig — dort das Release-Archiv von Hand herunterladen.

## Windows XP und Vista

Theorie, kein Build:

- Rust unterstützt XP nicht offiziell; es gibt das rust9x-Projekt (Rust 1.76 und
  `*-rust9x-windows-*`-Ziele), aber GrazySAI benutzt Sprachmerkmale, die neuer als 1.76 sind, und rust9x
  selbst ist „nicht stabil“.
- Die Fenster- und OpenGL-Schicht (winit, glutin) zielt auf Windows 7+: sie braucht Windows-7-APIs (Touch
  Input, DPI, DWM). Unter XP müsste die Fensterschicht ersetzt und das Zeichnen software-seitig erledigt werden.
- XP-Treiber mit OpenGL 2.0+ sind selten; alte Karten haben nur OpenGL 1.1 (Windows-Software-Renderer).
- Vista: das `win7`-Ziel benutzt an einigen Stellen Windows-7-APIs; ein Lauf auf Vista ist weder geprüft noch zugesagt.

Fazit: XP und Vista bräuchten ein separates leichtes Programm (32-Bit, Software-Rendering, ein eigenes
Win32-Fenster) — ein separates Projekt, kein GrazySAI-Build.

## Quellen

- Rust: [rust9x](https://github.com/rust9x/rust/wiki), [XP-Status](https://github.com/rust-lang/compiler-team/issues/378), [Diskussion](https://internals.rust-lang.org/t/is-there-a-timeline-for-officially-ending-xp-support/11109)
- FreeBSD: [VM-Images und base.txz](https://download.freebsd.org/releases/)