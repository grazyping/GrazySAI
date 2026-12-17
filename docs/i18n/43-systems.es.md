# Sistemas

[English](43-systems.en.md) | [Русский](../43-systems.md) | [Українська](43-systems.uk.md) | [Deutsch](43-systems.de.md) | [Français](43-systems.fr.md) | **Español** | [Português](43-systems.pt.md) | [日本語](43-systems.ja.md) | [中文](43-systems.zh.md) | [한국어](43-systems.ko.md)

Dónde se ejecuta GrazySAI, cómo se compila y qué se ha comprobado (octubre de 2026).

## Android 10+ (ARM64) · 1.5.1

[`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)

Abre el archivo en el dispositivo y confirma la instalación. Usa el selector de archivos del sistema para abrir y guardar dibujos.

Toca el lienzo con dos dedos para deshacer o con tres para rehacer. Mantén pulsado el lienzo para abrir la paleta rápida. Si usas un lápiz, puedes desactivar el dibujo con el dedo en los ajustes.

## Resumen

| Sistema | Build | Comprobado |
|---|---|---|
| Linux x86_64 (X11, Wayland mediante XWayland) | main, `cargo build --release` | máquina del desarrollador (KDE Plasma), pantalla Xvfb oculta |
| Windows 10 y 11 x86_64 | main, destino `x86_64-pc-windows-gnullvm` | Windows 11 real, Wine |
| Windows 7, 8, 8.1 x86_64 | por separado, `tools/build-win7.sh` | Wine en modo Windows 7 (no en un Windows 7 real) |
| FreeBSD 15 x86_64 | por separado, `tools/build-freebsd.sh` (en Linux) | máquina virtual FreeBSD 15.1, Xvfb: ventana, menús, un trazo |
| Windows Vista y XP | ninguna | consulte «Windows XP y Vista» |

## Linux: escritorios y gestores de ventanas

El programa es una ventana X11 ordinaria (en una sesión Wayland — mediante XWayland: solo así
el lápiz viene con presión). Las ventanas separadas (vistas flotantes, biblioteca de pinceles, paneles) son ventanas del sistema.

Comprobado en una pantalla oculta (`tools/wm-check.sh`: ventana, menú, teclas): Openbox (base de LXDE y
LXQt), Fluxbox, IceWM, i3, bspwm, Metacity (GNOME Flashback). KDE Plasma es la máquina del desarrollador
(X11 y Wayland). GNOME (Mutter), Xfce (xfwm4), Cinnamon (Muffin), MATE (Marco), awesome,
Sway e Hyprland no se pudieron iniciar sin una sesión completa — se agradecen los comentarios; en los
compositores de Wayland el programa funciona mediante XWayland.

## FreeBSD

Compilado en Linux: destino `x86_64-unknown-freebsd`, clang y lld de llvm-mingw, el
`base.txz` de FreeBSD 15.1 como sysroot. El lápiz viene mediante XInput 2, como en Linux (el cfg `xdg` en
`build.rs`: Linux y FreeBSD son escritorios freedesktop). Paquetes necesarios: `xorg` (o
`xorg-vfbserver` para las comprobaciones), `mesa-dri`, `mesa-libs`, `libxkbcommon`.

Instalación: el paquete de la versión — `pkg add grazysai-VERSION.pkg` (`pkg` instala Mesa y las
bibliotecas X11 por sí solo), o el archivo `freebsd-x86_64.tar.gz`. El paquete lo compila
`tools/freebsd/mkpkg.sh` (`pkg create` en una máquina virtual de FreeBSD).

## Windows 7, 8 y 8.1

La biblioteca estándar de Rust exige Windows 10 desde la 1.78. Para Windows 7 — el
destino `x86_64-win7-windows-gnu` (tier 3): Rust nightly y `-Zbuild-std`. Además:

- en la tabla de importación, `combase.dll` pasa a ser `ole32.dll` (donde vive `CoTaskMemFree` en Windows
  7), y `PathCchStripPrefix` (ausente antes de Windows 8, lo usa el portapapeles) viene de un diminuto
  `gspathcch.dll` colocado junto al programa;
- se necesita el Universal C Runtime (actualización KB2999226; normalmente presente en un Windows 7
  SP1 actualizado) y un controlador gráfico con OpenGL 2.0 o más nuevo.

El actualizador integrado («Ayuda → Buscar actualizaciones») usa el `curl` y el `tar` del sistema: Windows 7/8
y FreeBSD no los tienen de forma predeterminada — descargue ahí el archivo de la versión a mano.

## Windows XP y Vista

Teoría, sin build:

- Rust no admite XP oficialmente; existe el proyecto rust9x (Rust 1.76 y
  destinos `*-rust9x-windows-*`), pero GrazySAI usa funciones del lenguaje más nuevas que 1.76, y rust9x
  en sí es «inestable».
- La capa de ventana y OpenGL (winit, glutin) apunta a Windows 7+: necesita las API de Windows 7 (touch
  input, DPI, DWM). En XP habría que sustituir la capa de ventana y hacer el dibujo por software.
- Los controladores de XP con OpenGL 2.0+ son raros; las tarjetas viejas solo tienen OpenGL 1.1 (el renderizador por software de Windows).
- Vista: el destino `win7` usa las API de Windows 7 en algunos lugares; ejecutarse en Vista no está comprobado ni prometido.

Conclusión: XP y Vista requerirían un programa ligero aparte (32 bits, renderizado por software, su propia
ventana Win32) — un proyecto aparte, no un build de GrazySAI.

## Fuentes

- Rust: [rust9x](https://github.com/rust9x/rust/wiki), [estado de XP](https://github.com/rust-lang/compiler-team/issues/378), [discusión](https://internals.rust-lang.org/t/is-there-a-timeline-for-officially-ending-xp-support/11109)
- FreeBSD: [imágenes de VM y base.txz](https://download.freebsd.org/releases/)