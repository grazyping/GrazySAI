# Tus propios pinceles de GrazySAI: crearlos y compartirlos

[English](37-brushes-guide.en.md) | [Русский](../37-brushes-guide.md) | [Українська](37-brushes-guide.uk.md) | [Deutsch](37-brushes-guide.de.md) | [Français](37-brushes-guide.fr.md) | **Español** | [Português](37-brushes-guide.pt.md) | [日本語](37-brushes-guide.ja.md) | [中文](37-brushes-guide.zh.md) | [한국어](37-brushes-guide.ko.md)

Un pincel es un archivo `.gsbrush` (un pincel) o `.gsbrushes` (un conjunto). Lo más fácil para
crear uno es el taller **GrazySAI Studio** que se entrega junto con GrazySAI (`GrazySAI-Studio`, en
Windows `GrazySAI-Studio.exe`). Estructura del archivo — [docs/35-gsbrush-format.md](../35-gsbrush-format.md).

## En 5 minutos

1. Abre GrazySAI y GrazySAI Studio a la vez.
2. En el taller, pestaña «Pincel»: «Nuevo» → un tipo (lápiz, pincel, acuarela…), un nombre.
3. «Punta» → «Crear: spray» (o «Añadir imagen…» para tu propia imagen).
4. «Dinámica» → «+ Enlace…» → «Aleatorio → Dispersión», sube el punto derecho de la curva.
5. Mira el trazo de muestra — se redibuja con cada cambio; puedes dibujar en la tira de prueba.
6. **«Exportar a GrazySAI»** — el pincel aparece al final de la cuadrícula del programa de pintura,
   etiquetado «Studio». Pinta con él, vuelve al taller, ajusta, «Exportar» de nuevo — el pincel se
   reemplaza.
7. Listo — «Guardar como…» (`.gsbrush`) y envía el archivo. El destinatario lo abre con «Archivo →
   Abrir» o lo arrastra a la ventana de GrazySAI.

## De qué consta un pincel

| Sección | Qué aporta |
|---|---|
| Tipo | comportamiento: lápiz — pintura uniforme; pincel y acuarela — mezcla con el lienzo; goma |
| Tamaño y densidad | diámetro, opacidad, presión sobre ellos; dureza del borde; separación entre huellas |
| Mezcla | para pincel, acuarela, rotulador: cuánto color del lienzo y transparencia se captura |
| Punta | un círculo o una imagen; «Rotar», «Grosor» (aplastar), «a lo largo del trazo» (girar con el trazo), una serie de imágenes «aleatorio» |
| Textura | un patrón que retiene la pintura (sus partes oscuras) |
| Dinámica | enlaces «entrada → curva → parámetro»: presión, velocidad, dirección, distancia, aleatorio → tamaño, densidad, rotación, grosor, dispersión |
| Desde plugin | dinámica personalizada escrita en Luau (docs/36-plugins.en.md) |

## Recetas

| Pincel | Cómo |
|---|---|
| Pluma caligráfica | punta círculo, grosor 20 %, rotación 45° |
| Lápiz que se afina al final | «Distancia → Tamaño» con una curva que cae a la derecha; escala 300–600 px |
| Spray | punta «spray», separación 0.5–1; «Aleatorio → Dispersión» y «Aleatorio → Rotar» |
| Tiza | punta «tiza», «Aleatorio → Rotar», densidad 70 % |
| Pincel seco | tipo «Pincel», una textura, «Velocidad → Densidad» con una curva descendente |
| Patrón de sello | tu propia imagen, separación 1.2–2 (las huellas no se fusionan) |

## Imágenes de punta

- PNG con transparencia: la pintura es la parte opaca; sin transparencia: la pintura es la parte
  oscura.
- Los pinceles de GIMP (`.gbr`, `.gih` — un conjunto), Photoshop (`.abr`), las puntas de los pinceles
  de Krita y Clip Studio Paint también funcionan (ábrelos simplemente en GrazySAI).
- El lado largo de la imagen se reduce a 512 px — un pincel no necesita más.

## Compartir

Un archivo de pincel es un zip ordinario: envíalo, ponlo en un sitio web o en un repositorio. Solo
contiene ajustes e imágenes; el programa los verifica al abrir (tamaños, nombres sin rutas). Aún no
hay un catálogo de pinceles compartido; cuando exista, será un repositorio abierto con una lista de
archivos.