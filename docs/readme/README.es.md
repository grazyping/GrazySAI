# GrazySAI

[English](../../README.md) | [Русский](README.ru.md) | [Українська](README.uk.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | **Español** | [Português](README.pt.md) | [日本語](README.ja.md) | [中文](README.zh.md) | [한국어](README.ko.md)

**Un programa de pintura gratuito para dibujar y animar, con una sensación y un motor de
pinceles modelado en PaintTool SAI 2.** Funciona en Windows, Linux, FreeBSD y Android, trabaja
con tabletas gráficas y abre archivos `.sai2` y lee archivos `.sai` de PaintTool SAI 1.
Versión 1.5.2.

![GrazySAI: la ventana de pintura con el navegador, la rueda de color, las capas y las herramientas](../screenshot.png)

## Pruébelo en un minuto

1. Abre [**Releases**](https://github.com/grazyping/GrazySAI/releases/latest) y elige el archivo de tu sistema.
2. En el ordenador, descomprime el archivo y ejecuta el programa. En Android, instala el APK firmado.
   - **Android 10+ (ARM64)** — [`GrazySAI-1.5.2-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.2/GrazySAI-1.5.2-android-arm64-signed.apk)
   - **Windows**: `GrazySAI-…-windows-x86_64.zip` → `GrazySAI.exe` (Windows 7 y 8 tienen su propio archivo).
   - **Linux**: `GrazySAI-…-linux-x86_64.tar.gz` → `./GrazySAI` · [AppImage](https://github.com/grazyping/GrazySAI/releases/download/v1.5.2/GrazySAI-1.5.2-x86_64.AppImage) · [Flatpak](https://github.com/grazyping/GrazySAI/releases/download/v1.5.2/GrazySAI-1.5.2-x86_64.flatpak).
   - **FreeBSD**: un paquete `.pkg` o un archivo.
3. En el ordenador, arrastra el dibujo a la ventana. En Android, ábrelo con el selector de archivos del sistema.

El programa se actualiza solo desde GitHub: cuando sale una nueva versión, aparece un
aviso discreto en la barra de menús. La interfaz habla 10 idiomas y elige el suyo
automáticamente.

## Lo que puede hacer

**Pintar**
- Pinceles que se comportan como los de SAI: lápiz, aerógrafo, pincel, acuarela,
  rotulador, goma. Mezclan la pintura con el lienzo: mezcla, dilución, persistencia. Un
  estabilizador para líneas suaves.
- Capas con carpetas, recorte, máscaras, los 28 modos de fusión, textura de papel,
  efectos de capa (Fringe, Binary Color) y estilos de capa (trazo, sombra, brillo).
- Selecciones (rectángulo, lazo, varita mágica), transformación, bote de pintura,
  filtros, reglas (línea, elipse), curvas y formas en capas de trazo, capas de texto.
- Una biblioteca de pinceles con sus propias formas y texturas; se pueden importar
  pinceles de SAI 2, Photoshop, Krita y Clip Studio. Un programa aparte de **taller de
  pinceles** (`GrazySAI-Studio`) ayuda a diseñar pinceles y plugins.

**Animar**
- Una línea de tiempo con carpetas de animación y celdas, cebolla, reproducción y
  exportación a GIF, APNG, fotogramas PNG y MP4.
- Animación **Puppet** como en After Effects: fije una imagen y arrástrela, toda la malla
  la sigue. Los clips reciben claves en la línea de tiempo.

**Trabajar con 3D**
- Capas 3D a partir de modelos glTF, VRM, OBJ, FBX, PMX y COLLADA, con poses, cámara y
  conversión a líneas para calcar.

**Haga la ventana suya**
- Paneles que se acoplan como en Clip Studio («Ventana → Paneles acoplables»), espacios de
  trabajo, búsqueda de comandos (Ctrl+Shift+P), una barra de acceso rápido, sus propios
  atajos y botones del lápiz, acciones automáticas (grabe una secuencia de comandos y
  reprodúzcala con un botón).

**Intercambiar archivos**
- Lee archivos `.sai` de PaintTool SAI 1; lee y escribe `.sai2` (incluidos archivos SAI 2
  antiguos), PSD y PSB con capas, OpenRaster, PNG, JPEG, WebP, TIFF, BMP, TGA y QOI.
- Abre archivos `.clip` de Clip Studio Paint: las capas de ráster y las carpetas siguen
  siendo editables; los modelos 3D incrustados se convierten en capas 3D editables
  ocultas; otros objetos sin ráster descifrado usan la vista previa incrustada. Guarde
  los cambios como `.sai2`, PSD u OpenRaster.
- **GrazySAI Convert** (`GrazySAI-Convert`) convierte lotes completos de imágenes y
  modelos 3D de un formato a otro, incluidos los modelos 3D `.clip` incrustados a OBJ o
  GLB.

**Tabletas**: la presión del lápiz, la inclinación y la rotación funcionan en Linux
(XInput 2) y Windows (Windows Ink, WinTab). Se incluye un lápiz y una tableta virtuales
para probar sin hardware.

## Obtener más información

- [**Manual de usuario**](../i18n/manual.es.md)
- [**Hoja de ruta**](../roadmap/ROADMAP.es.md) · [Milestones](https://github.com/grazyping/GrazySAI/milestones)
- ¿Encontró un error o quiere una función? Abra un [issue](https://github.com/grazyping/GrazySAI/issues).
  Más ayudan una breve descripción y, si puede, el archivo que muestra el problema.
- Las traducciones son archivos de texto simples en `crates/paint-app/lang/` (consulte abajo).

La documentación técnica en `docs/` (formatos de archivos, algoritmos) está escrita en ruso.

## Compilar desde el código fuente

```bash
cargo build --release -p paint-app      # editor: target/release/GrazySAI [file.sai2]
cargo build --release -p paint-studio   # taller de pinceles
cargo build --release -p paint-convert  # convertidor
cargo build --release -p paint-cli      # línea de comandos: comparaciones, renderizado, inspección .sai2
cargo test --workspace --release
```

Compilación de Windows desde Linux: objetivo `x86_64-pc-windows-gnullvm`, enlazador
llvm-mingw (ruta en `.cargo/config.toml` — ajústelo para su máquina).

Las pruebas que usan los archivos de ejemplo del autor los buscan en `~/SAI2` (o en
`SAI2_SAMPLES`); si faltan los archivos, esas pruebas se omiten.

## Traducciones

Cada idioma es un archivo de texto simple `crates/paint-app/lang/<code>.txt` con líneas
`texto fuente ruso = traducción`; `{0}`, `{1}` son valores que inserta el programa. La
prueba `every_key_is_translated` (`cargo test -p paint-app`) comprueba que cada cadena
de la interfaz tenga una traducción en cada archivo. Las correcciones y nuevos idiomas
son bienvenidos como pull requests.

## Estructura del proyecto

| Directorio | Qué |
|---|---|
| `crates/paint-core` | Píxeles, teselas, capas, mezcla, motor de pinceles, trazos, formas vectoriales, remuestreo, animación, puppet |
| `crates/paint-formats` | `.sai2`, PSD, OpenRaster y lectura/escritura de imágenes; la tabla de formatos compartida |
| `crates/paint-app` | La ventana del editor (egui), traducciones en `lang/` |
| `crates/paint-3d` | Modelos 3D: lectura, poses, renderizado, exportación a GLB y OBJ |
| `crates/paint-studio` | Taller de pinceles y plugins |
| `crates/paint-convert` | Convertidor por lotes |
| `crates/paint-cli` | Línea de comandos para comparaciones con el programa de referencia |
| `crates/pen-test` | Registro de eventos del lápiz (Windows Ink, WinTab, XInput 2) |
| `crates/virtual-tablet` | Tableta virtual vía `/dev/uinput` (Linux) |
| `docs/` | Plan, formato `.sai2`, las reglas del programa con nuestras palabras, comparaciones, interfaz |
| `tools/` | Release, comprobaciones en una pantalla oculta, lápiz virtual |

## Sobre el nombre y la licencia

Hasta la versión 0.8.42, GrazySAI se llamaba **SOsai**. El archivo final de compatibilidad
de SOsai enlaza a [las nuevas versiones de GrazySAI](https://github.com/grazyping/GrazySAI/releases/latest);
las próximas versiones usan solo el nombre GrazySAI.

MIT — consulte [LICENSE](../../LICENSE). GrazySAI es un proyecto independiente y no está afiliado a
SYSTEMAX Software Development, el autor de PaintTool SAI; los nombres SAI y PaintTool SAI
pertenecen a su propietario. El código está escrito desde cero basándose en el
comportamiento observado del programa y su formato de archivo; no hay código de
PaintTool SAI en este repositorio.