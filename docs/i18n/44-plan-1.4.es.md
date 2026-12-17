# Plan 1.4.0 — de Clip Studio Paint

[English](44-plan-1.4.en.md) | [Русский](../44-plan-1.4.md) | [Українська](44-plan-1.4.uk.md) | [Deutsch](44-plan-1.4.de.md) | [Français](44-plan-1.4.fr.md) | **Español** | [Português](44-plan-1.4.pt.md) | [日本語](44-plan-1.4.ja.md) | [中文](44-plan-1.4.zh.md) | [한국어](44-plan-1.4.ko.md)

Información antes del trabajo (octubre de 2026): cómo está hecho en Clip Studio Paint (CSP) y
otros programas, qué ya hay en GrazySAI, cómo hacerlo. Aún no hay código para esta sección.

## 1. Auto Actions

**En CSP** hay la paleta «Auto Actions» (Ventana): botón de grabación, los pasos, stop; se
inicia con doble clic o «Iniciar», se puede empezar por el paso elegido. Los pasos se editan:
copiar, reordenar, eliminar, desactivar con una marca. Las acciones se agrupan en conjuntos
(como carpetas), los conjuntos se comparten vía Clip Studio Assets. Se graban los comandos de
menús y diálogos (filtros, capas, selección, transformación); el dibujo en el lienzo, el cambio
de herramienta, el deshacer y el reordenamiento de capas no se graban. Similar a las «Acciones»
(Actions) de Photoshop.

**En nuestro caso:** la grabación de procesos (`.gsrec`) escribe cada paso del dibujo para el
vídeo, pero no los comandos; los plugins Lua llaman a los comandos del programa.

**Cómo hacerlo:** cada comando de menú tiene su nombre y sus parámetros (los mismos que ven los
plugins); la grabación es una lista «comando + parámetros del diálogo» en un archivo de
conjunto (texto, como `.gsbrush`); una paleta de acciones con conjuntos, marcas, «iniciar desde
el elegido»; una acción es una entrada del historial (deshacer completo). El intercambio — por
archivo de conjunto.

## 2. Estilos de capa y Gradient Map

**En CSP:** «Layer Property»: **borde** (una línea sólida del grosor y el color dados, o un
«borde de acuarela»), **tono** (retícula de puntos), **color de capa** (recolorir a un solo
color); para las capas vectoriales y las carpetas, lo mismo. **Gradient Map** es una capa de
corrección: los colores de las capas de abajo se convierten en degradado según el brillo (los
nodos — colores de oscuro a claro); hay conjuntos de degradados, edición con doble clic,
máscara de capa; lo mismo en «Edición» — enseguida y sin vuelta atrás. En Photoshop hay
«Estilos de capa» (contorno, sombra, sombra interior, resplandor, biselado, superposición de
color/degradado) y una capa de relleno «Gradient Map».

**En nuestro caso:** «efectos de capa» como en SAI (textura y efecto), máscaras, modos de fusión,
filtros «Tono y saturación», «Brillo y contraste»; no hay capas de corrección.

**Cómo hacerlo:** capas de corrección (un nuevo tipo de capa: parámetros en lugar de píxeles,
actúa sobre todo lo de abajo en su carpeta) — Gradient Map, niveles, curvas, tono/saturación;
estilos de capa — una lista de efectos en una capa, que se calculan al componer: borde, sombra,
resplandor, superposición de color, tono. En `.sai2` de SAI 2017 esto no está — se guarda en un
bloque propio (como la capa 3D), y en la capa misma se escribe la imagen ya hecha, para que SAI
vea el resultado. PSD: los estilos de capa y Gradient Map son bloques PSD nativos (`lfx2`,
`grdm`), se pueden leer y escribir.

## 3. Traspaso desde otros programas (3D)

**En CSP** se aceptan: los formatos propios `cs3c`, `cs3o`, `cs3s`, así como FBX, 6KT, 6KH
(Shade), LWO, LWS (LightWave), OBJ, GLB, glTF, VRM. **Cinema 4D** no da su formato `.c4d` hacia
afuera, pero guarda FBX, glTF, Alembic, COLLADA (1.4/1.5), OBJ y USD — el camino de C4D hacia
nosotros: **FBX o glTF**. Lo mismo en Blender, Maya, 3ds Max, Houdini, ZBrush, Daz Studio,
VRoid, MMD (PMX — vía Blender).

**En nuestro caso:** glTF/GLB y OBJ (esqueleto, poses, morphs, texturas); en 1.4.0 se añaden
FBX (ufbx), VRM, PMX y COLLADA.

**Qué añadir (por utilidad):**
1. **FBX** — el formato de intercambio principal (C4D, Maya, Max, Mixamo, Daz). Lector: la
   biblioteca ufbx (C, un par de archivos, licencia MIT/dominio público; hay un enlace Rust
   `ufbx`).
2. **VRM** — es glTF con extensiones (VRoid, avatares): el esqueleto ya se lee, añadir los
   nombres de huesos VRM, las expresiones faciales (blend shapes), los materiales MToon — de
   forma simplificada.
3. **COLLADA (`.dae`)** — XML, paquetes viejos y SketchUp.
4. **USD/USDZ**, **Alembic** — bibliotecas pesadas (C++), sobre todo para animación y caché;
   dejarlo para luego, recomendar la salida a glTF.
5. **PMX** (MikuMikuDance) — un formato binario simple, muchos modelos de personajes.

## 4. Ajuste propio de la interfaz

**En CSP:** «Command Bar» (iconos de los comandos de menú y de las herramientas), «Quick Access»
(varios conjuntos, con etiquetas, se mueve), espacios de trabajo (la disposición de las paletas
se guarda y se cambia), combinaciones de teclas propias para todo (con conflictos), «teclas
modificadoras» (qué hacen Mayús/Ctrl/Alt/espacio en cada herramienta), ajuste de las teclas
laterales de la tableta. **Krita:** los paneles acoplables en cualquier orden, guardados como
espacios de trabajo, las barras de herramientas se editan con el clic derecho (orden, etiquetas,
tamaño de los iconos), búsqueda por comandos, dos combinaciones por comando, «entrada del
lienzo» (gestos del lápiz y del ratón). **Photoshop:** espacios de trabajo, menú propio (ocultar
elementos, pintarlos), barra de herramientas propia.

**En nuestro caso:** «Teclas rápidas…» (combinaciones propias), disposición de los paneles
(izquierda/derecha, paneles sueltos), escala de la interfaz, tema oscuro, plugins Lua.

**Cómo hacerlo:** espacios de trabajo (nombre → disposición y visibilidad de los paneles,
tamaño, tema); un panel «Quick Access» con cualquier comando (los iconos Phosphor de los menús)
y varios conjuntos; búsqueda por comandos (como Ctrl+Mayús+P); ajuste de los gestos del lienzo
(qué hacen espacio, botón derecho, botones del lápiz); los botones del lápiz y las teclas de la
tableta — asignarles comandos (de la sección «Tablets»).

## Fuentes

- CSP: [Auto Actions](https://help.clip-studio.com/en-us/manual_en/720_preferences/Auto_Actions.htm), [Layer Property](https://help.clip-studio.com/en-us/manual_en/180_layers/Layer_properties.htm), [Gradient Map](https://www.clip-studio.com/site/gd_en/csp/userguide/csp_userguide/500_menu/500_menu_layer_shikichou_gradation.htm), [importación 3D](https://help.clip-studio.com/en-us/manual_en/660_3d/Importing_3D_Files.htm), [espacio de trabajo](https://tips.clip-studio.com/en-us/articles/4626), [combinaciones de teclas](https://tips.clip-studio.com/en-us/articles/5167)
- Cinema 4D: [formatos de intercambio](https://help.maxon.net/c4d/en-us/)
- FBX: [ufbx para Rust](https://docs.rs/crate/ufbx/0.11.0)
- Krita: [navegación y ajuste](https://docs.krita.org/Navigation)