# Grabación del proceso: estructura del archivo (`.gsrec`)

[English](40-recording.en.md) | [Русский](../40-recording.md) | [Українська](40-recording.uk.md) | [Deutsch](40-recording.de.md) | [Français](40-recording.fr.md) | **Español** | [Português](40-recording.pt.md) | [日本語](40-recording.ja.md) | [中文](40-recording.zh.md) | [한국어](40-recording.ko.md)

Una grabación es un archivo junto a la imagen (`picture.sai2.gsrec`), que solo se añade al final.
Código — `crates/paint-formats/src/record.rs`, menú y ventana — `crates/paint-app/src/recording.rs`.

## Cómo se graba

- Cada capa tiene un número `Layer::uid` (una capa copiada recibe el suyo). La numeración
  empieza en «el segundo del inicio × 2²⁰», para que los números no se repitan ni entre inicios;
  cuando se continúa una grabación, las capas vuelven a recibir los números de su último fotograma
  (misma profundidad, tipo y nombre).
- El documento lleva un diario de cambios (`Document::journal`): qué teselas 256×256 de qué capa
  han cambiado, qué capa cambió entera (insertar, borrar, curvas, máscara), si cambió el lienzo.
  El historial, undo y redo lo llenan.
- Una vez por fotograma de ventana (no durante un trazo de pincel), el grabador toma el diario y
  escribe las teselas, luego un fotograma — el árbol de capas con propiedades. La compresión y las
  escrituras a disco ocurren en un hilo aparte; el archivo se vacía tras cada fotograma, así que
  ante un fallo se pierde como mucho un paso.
- Cada inicio de grabación comienza con un fotograma completo (lienzo y todas las capas).

## Registros

Cabecera `GSREC\x01\0\0`, luego registros: tipo (1 byte), longitud (u32 LE), datos.

| Tipo | Datos |
|---|---|
| `K` lienzo | ancho u32, alto u32, fondo RGBA (A = 0 — transparente) |
| `C` capa vaciada | número de capa u64 |
| `T` tesela | número de capa u64, x i32, y i32 (en teselas), bandera: 1 — a continuación directamente RGBA8 256×256, comprimido deflate; 0 — tesela vacía |
| `S` detenido | vacío: el usuario detuvo la grabación (abrir la imagen no la continúa automáticamente) |
| `F` fotograma (paso) | tiempo, ms desde 1970 (u64), fondo RGBA, número de nodos u32, nodos: número u64, profundidad u8, banderas u8 (1 visible, 2 carpeta, 4 recorte, 8 carpeta pasante), opacidad u8, modo u8 (índice en `BlendMode::ALL`), longitud del nombre u16, nombre UTF-8 |

Un último registro truncado (fallo en plena escritura) se omite al leer.

## Exportación

Las teselas se agrupan por número de capa; en cada paso elegido, un documento se reconstruye desde
el árbol del fotograma (las capas excluidas quedan invisibles), se fusiona, se reduce (lados pares),
se marca con marca de agua y se convierte en un fotograma APNG (crate `png`, solo el rectángulo
modificado). El archivo se lee en una sola pasada, las teselas se descomprimen si hace falta, y el
vídeo va directo al disco: 1500 trazos de pincel sobre un lienzo 3000×3000 (grabación de 95 MB) se
exportan en ~35 s usando ~110 MB de memoria. Los pasos se eligen uniformemente para que el vídeo dure
el tiempo elegido; el último paso siempre se incluye. Con contraseña, el vídeo va a un zip con
cifrado AES-256 (crate `zip`).

Por qué APNG y no MP4: los codecs H.264 y similares están patentados, mientras que APNG se abre en
cualquier navegador y se escribe con nuestro propio código. AV1 (`rav1e`) se puede añadir más tarde.