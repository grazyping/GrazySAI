# Tabletas gráficas

[English](42-tablets.en.md) | [Русский](../42-tablets.md) | [Українська](42-tablets.uk.md) | [Deutsch](42-tablets.de.md) | [Français](42-tablets.fr.md) | **Español** | [Português](42-tablets.pt.md) | [日本語](42-tablets.ja.md) | [中文](42-tablets.zh.md) | [한국어](42-tablets.ko.md)

Cómo GrazySAI obtiene el lápiz y qué debe aportar el controlador. Recopilado a partir de la
documentación de los fabricantes, el kernel de Linux y las discusiones de usuarios (octubre de 2026).

## De dónde el programa toma el lápiz

| Sistema | Método | Da | Cómo activar |
|---|---|---|---|
| Windows | **WinTab** (`Wintab32.dll` lo instala el controlador) | presión, inclinación, rotación, el extremo posterior del lápiz | «Ajustes → Windows: lápiz vía WinTab» (por ahora desactivado de forma predeterminada: aún no se ha probado con una tablet real — cuéntenos si les funciona) |
| Windows | **Windows Ink** (sistema) | presión | de forma predeterminada; casilla «Windows Ink» en el controlador |
| Linux, X11 y XWayland | **XInput 2** | presión, inclinación, rotación, el extremo posterior del lápiz | nada que hacer |
| Linux, Wayland directo | `zwp_tablet_v2` | — | aún no: la ventana se abre vía XWayland |
| FreeBSD | XInput 2 (como Linux) | presión, inclinación | consulte el tema «Sistemas» (43-systems.es.md) |

Si funcionan ambos métodos de Windows, se toma WinTab mientras envíe paquetes; sin ellos — Windows Ink.
La barra de estado muestra de dónde viene la presión: «lápiz (WinTab)», «lápiz (Windows Ink)», «lápiz
(XInput 2)» o «ratón».

La inclinación y la rotación alimentan la dinámica del pincel: las entradas «Inclinación del lápiz»,
«Hacia dónde está inclinado el lápiz», «Rotación del lápiz» (panel del pincel → «Dinámica»).

Sobre el lienzo, el cursor del sistema se oculta cuando está activado el círculo de tamaño del pincel o
el cursor-punto: el puntero dibujado por el programa sigue visible incluso al trabajar con la tablet vía
XInput 2.

## Marcas y controladores

| Marca | Gamas | Windows: WinTab / Ink | Linux |
|---|---|---|---|
| Wacom | One, Intuos, Intuos Pro, Cintiq, Cintiq Pro, Movink | ambos (WinTab es nativo en Wacom) | controlador de kernel `wacom` y `xf86-input-wacom` / libinput |
| XP-Pen | Deco, Deco Pro, Artist, Artist Pro, Innovator | ambos; Ink es una casilla en el controlador | `hid-uclogic` en el kernel (modelos UGEE v2, Artist 24 Pro desde 6.19) y el controlador propio de XP-Pen |
| Huion | Inspiroy, Kamvas, Kamvas Pro | ambos; Huion aconseja igualar el modo del controlador al del programa | `hid-uclogic` / DIGImend y el controlador propio de Huion |
| Gaomon | S, M, PD | ambos | `hid-uclogic` (muchos modelos comparten los controladores de Huion) |
| UGEE | M, S, U, Ugee 2150 | ambos | `hid-uclogic` (Linux 5.1 y posteriores) |
| Veikk | A, VK, Studio | ambos | el controlador propio de Veikk; en parte en el kernel |
| Xencelabs | Pen Tablet, Pen Display | ambos | el controlador propio de Xencelabs |
| Parblo, Artisul, Simbans, BOSTO | varios | normalmente ambos | casi siempre `hid-uclogic` o HID genérico |

Consejo para Windows: si no hay presión, cambie «Windows Ink» en el controlador (activar/desactivar) y
reinicie el controlador y GrazySAI; en GrazySAI se puede desactivar WinTab en los ajustes.

## Lo que instalan los controladores (comprobado en los propios controladores, octubre de 2026)

Se descargaron y desmontaron los controladores oficiales de Linux: XP-Pen 4.0.15, Huion 15.0.0.162,
UGEE 4.3.4, Veikk 3.5.10, Xencelabs 1.3.0 (el enlace de Gaomon 16.0.0.49 no devolvió ningún archivo).
Todos leen la tablet ellos mismos y crean un lápiz virtual vía `/dev/uinput`; en X11 sus ejes se llaman
«Abs Pressure», «Abs Tilt X», «Abs Tilt Y» — exactamente los que lee GrazySAI. Así que la presión y la
inclinación llegan igual con el controlador del fabricante o sin él (controlador de kernel `wacom` /
`hid-uclogic`).

Windows: el controlador XP-Pen 4.0.19 se instaló en el PC de prueba — coloca `Wintab32.dll`; GrazySAI
con WinTab activado la carga y, sin tablet conectada, escribe «WinTab está pero no se encontró tablet —
Windows Ink».

Descomprimidos sin ejecutarlos, los controladores de Windows: Wacom 6.4.12-3, Gaomon 16.0.0.194,
XP-Pen 4.0.19. En Wacom y Gaomon, la `Wintab32.dll` (x86 y x64; en Wacom también ARM64) expone todas
las funciones que llama GrazySAI, incluidas `WTInfoW` y `WTOpenW`; en el instalador de XP-Pen 4.0.19 la
biblioteca viene empaquetada más adentro y solo se leyó en el PC de prueba. El controlador de Gaomon
guarda una lista de programas en `WintabMapMode.ini` (ahí están SAI y SAI2, GrazySAI no — por eso se
aplica el modo predeterminado). Las unidades de inclinación las fija el controlador, por eso GrazySAI
ahora las toma de `DVC_ORIENTATION` en vez de suponer décimos de grado; el extremo posterior del lápiz
también se detecta por `TPS_INVERT`. Nada de esto se ha probado con una tablet real en Windows. El
controlador de Windows de Huion no se descargó: su página no da enlaces directos.

Wacom: el controlador X11 `xf86-input-wacom` 1.2.3 (comprobado en sus fuentes) etiqueta los ejes igual —
«Abs Pressure», «Abs Tilt X/Y», y la rotación del Art Pen y la rueda «Abs Rotation Z» y «Abs Wheel», que
GrazySAI también lee. Los controladores de Windows de Wacom, Huion y Gaomon solo se descargan de
páginas de selección de modelo sin enlaces directos, por eso no se analizaron.

## Modelos comprobados

| Modelo | Sistema | Método | Qué se comprobó |
|---|---|---|---|
| XP-Pen Artist 24 Pro | Linux (X11, XWayland) | XInput 2 | presión, extremo posterior del lápiz |
| Lápiz virtual (`PAINT_VIRTUAL_PEN`) | Linux, Windows (Wine) | Windows Ink | presión, toques, goma |
| — | Windows bajo Wine, sin tablet | WinTab | arranca; sin tablet se queda en Windows Ink; WinTab aún no probado con una tablet real |

Los demás modelos — según los comentarios: escriban en [Issues](https://github.com/grazyping/GrazySAI/issues)
qué modelo y qué muestra la barra de estado.

## Fuentes

- Huion: [la presión no funciona en una aplicación](https://support.huion.com/en/support/solutions/articles/44002618549), [ajustes del controlador V15](https://support.huion.com/en/support/solutions/articles/44002356041)
- Krita: [WinTab y Windows Ink](https://krita-artists.org/t/difference-between-wintab-and-windows-ink-input/12781)
- Kernel de Linux: [XP-Pen Artist 24 Pro en 6.19](https://www.phoronix.com/news/Linux-6.19-XP-PEN-Artist-24-Pro), [adiciones UC-Logic en 5.1](https://www.phoronix.com/news/Linux-5.1-UC-Logic-Additions), [XP-Pen Deco L](https://www.phoronix.com/news/Linux-5.20-XP-PEN-Deco-L), [DIGImend](https://github.com/DIGImend/digimend-kernel-drivers/releases)