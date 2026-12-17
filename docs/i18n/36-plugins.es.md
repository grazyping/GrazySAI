# Plugins de GrazySAI: cómo escribir el tuyo

[English](36-plugins.en.md) | [Русский](../36-plugins.md) | [Українська](36-plugins.uk.md) | [Deutsch](36-plugins.de.md) | [Français](36-plugins.fr.md) | **Español** | [Português](36-plugins.pt.md) | [日本語](36-plugins.ja.md) | [中文](36-plugins.zh.md) | [한국어](36-plugins.ko.md)

Un plugin es un pequeño programa en el lenguaje **Luau** (una variante de Lua) que añade comandos al
menú «Complementos» y modifica el dibujo abierto. Se puede escribir en cualquier editor de texto; no
hace falta compilador.
Ejemplos — en la carpeta [`plugins/examples/`](../../plugins/examples/).

Lo más práctico es escribir plugins en el taller **GrazySAI Studio** (pestaña «Complemento»): hay
preajustes, la prueba en la imagen de muestra con errores por línea y el botón «Exportar a
GrazySAI» — el plugin aparece enseguida en el menú del dibujo abierto. Abajo — cómo hacer lo mismo a
mano.

## Android · 1.5.1

El explorador de complementos permite importar y exportar archivos con el selector de Android (SAF). Usa el portapapeles interno para copiar archivos entre carpetas. Exporta los archivos que quieras conservar antes de vaciar la caché privada de la aplicación.

## El primer plugin en 10 minutos

1. Crea una carpeta con dos archivos.

   `plugin.txt`:

   ```
   id=myname.brighten
   name=Aclarar
   version=1.0
   author=Yo
   description=Hace que la capa sea más clara.
   api=1
   command.0.menu=Mis/Aclarar
   command.0.function=brighten
   command.0.param.0=amount slider 0 100 1 30 Cuánto, %
   ```

   `main.lua`:

   ```lua
   function brighten(p)
     local k = p.amount / 100
     canvas.map(function(r, g, b, a)
       return r + (255 - r) * k, g + (255 - g) * k, b + (255 - b) * k
     end)
   end
   ```

2. Empaqueta los dos archivos en un zip (sin carpeta dentro) y renómbralo a `aclarar.gsplugin`.
3. En GrazySAI: «Archivo → Abrir» este archivo (o arrástralo a la ventana) → «Instalar».
4. «Complementos → Mis → Aclarar» — se abre una ventana con el deslizador «Cuánto, %», luego
   «Aceptar».

Un error en el código se muestra en la barra de estado y en la ventana «Complementos → Gestionar
complementos…» con el número de línea, por ejemplo `myname.brighten/main.lua:3: attempt to index nil`.

## `plugin.txt`

Texto línea por línea `clave=valor`; las líneas que empiezan por `#` son explicaciones.

| Clave | Qué es |
|---|---|
| `id` | nombre del plugin en letras latinas, dígitos y `._-`, mejor «autor.plugin»; por él se sustituye el plugin al instalar una nueva versión |
| `name`, `version`, `author`, `description` | se muestran al instalar y en la ventana «Complementos» |
| `api` | versión de la API (ahora `1`); un plugin con versión superior no arrancará el programa antiguo |
| `command.N.menu` | ruta en el menú «Complementos»: `Submenú/Comando` (los comandos de plugins distintos con el mismo submenú — juntos) |
| `command.N.function` | nombre de la función en `main.lua` que se ejecuta al comando |
| `command.N.param.M` | campo de la ventana de parámetros (ver abajo); sin campos, el comando se ejecuta enseguida |

Los comandos se numeran desde 0 (hasta 64), los campos también desde 0 (hasta 32).

Campos:

| Tipo | Entrada | Valor en la función |
|---|---|---|
| deslizador | `id slider mín máx paso por_defecto Etiqueta` | número (paso 1 — entero) |
| casilla | `id check 0_o_1 Etiqueta` | `0` o `1` |
| selección | `id choice número Opción1\|Opción2\|… Etiqueta` | número de opción desde 0 |

La función recibe una tabla de valores: `p.amount`, `p.mode` …

## API

El plugin solo ve estas funciones y la parte segura de la biblioteca estándar de Luau (`math`,
`string`, `table`, `utf8`, `bit32`). Colores — números 0..255, sin premultiplicar por la opacidad;
coordenadas — píxeles del lienzo, (0, 0) — la esquina superior izquierda.

| Función | Qué hace |
|---|---|
| `canvas.width()`, `canvas.height()` | tamaño del lienzo |
| `canvas.get(x, y)` → `r, g, b, a` | punto de la capa actual (fuera — 0, 0, 0, 0) |
| `canvas.set(x, y, r, g, b[, a])` | poner un punto (a por defecto 255); los valores fraccionarios se redondean, lo sobrante se recorta a 0..255 |
| `canvas.map(f[, x0, y0, x1, y1])` | para cada punto del marco llamar a `f(r, g, b, a, x, y)`, escribir lo que devuelva (`r, g, b[, a]`); marco por defecto — la selección, sin él — todo el lienzo. Más rápido que `get`/`set` de uno en uno |
| `canvas.selection()` → `x0, y0, x1, y1` o `nil` | marco de la selección (los límites derecho e inferior no entran) |
| `canvas.selected(x, y)` → 0..1 | cuánto está seleccionado el punto (sin selección — 1) |
| `canvas.bounds()` → `x0, y0, x1, y1` o `nil` | marco de los puntos no vacíos de la capa |
| `canvas.new_layer([nombre])` | nueva capa sobre la actual; luego `get`/`set`/`map` trabajan con él |
| `color.get()` → `r, g, b` | color principal |
| `color.set(r, g, b)` | cambiar el color principal |
| `log(…)` | línea en el registro de la ventana «Complementos» (hasta 1000 líneas por ejecución) |

El plugin trabaja con la capa actual si es una capa ordinaria (no una carpeta ni una capa de
contornos).

## Dinámica de pincel propia

Un plugin puede dar a los pinceles una dinámica propia — una función que se llama a cada huella del
trazo. En `plugin.txt`:

```
dynamics.0.name=Temblor
dynamics.0.function=jitter
```

En `main.lua`:

```lua
function jitter(i)
  return { size = 0.6 + i.random * 0.6, angle = (i.random2 - 0.5) * 120, scatter = (i.random - 0.5) * 0.8 }
end
```

| Entrada (`i.…`) | Qué es |
|---|---|
| `pressure` | presión 0..1 |
| `speed` | recorrido de la punta por un evento de entrada, px |
| `direction` | dirección del trazo 0..1 (0 — a la derecha, 0,25 — abajo) |
| `distance` | recorrido desde el inicio del trazo, px |
| `random`, `random2` | dos números al azar 0..1 por huella (el trazo se repite igual) |

| Salida | Qué es |
|---|---|
| `size`, `density`, `ratio` | multiplicadores de tamaño, densidad y grosor de la huella |
| `angle` | giro de la huella, grados |
| `scatter` | desplazamiento transversal al trazo en fracciones del diámetro (con signo) |

Lo que falta en la respuesta — no cambia. Elegir la dinámica: ajustes del pincel → «Dinámica» → «Del
complemento» (en el programa de dibujo y en el taller); la elección se conserva en el pincel
(`dyn_plugin=id/nombre` en `brush.txt`) y funciona por encima de los enlaces «entrada → curva →
parámetro». En el paquete pueden haber solo dinámicas, sin comandos. La llamada cuesta una fracción
de microsegundo; por trazo — una instancia propia del área aislada (hasta 10 s y 64 MB); tras un
error la dinámica se desactiva hasta el final del trazo, el error — en la barra de estado y el
registro.

## Lo que un plugin no puede hacer

El código se ejecuta en un área aislada:

- sin acceso a archivos, red, sistema, otros programas (`io`, `os`, `debug`, `require`, `dofile`,
  `load` faltan);
- las tablas comunes (`math`, `string` …) solo de lectura;
- memoria — hasta 256 MB, tiempo — hasta 60 segundos, luego el plugin se detiene;
- cada ejecución — de cero: el plugin no guarda nada entre ejecuciones.

Todo lo que un plugin hizo al dibujo se cancela («Editar → Deshacer»): los cambios de cada capa — en
un paso, una nueva capa — en otro.

## Velocidad

Luau es un lenguaje interpretado: unos un millón de puntos por segundo vía `canvas.map`. Para
filtros en todo el lienzo grande son segundos; los filtros pesados se escriben en WebAssembly (abajo).

## Filtros en WebAssembly

Para trabajar con cada punto (desenfoques, convoluciones, efectos propios), un comando puede ser un
módulo de WebAssembly — se compila a partir de Rust, C, Zig y otros lenguajes. El programa corta la
zona (selección o todo el lienzo) en mosaicos 256×256, los procesa a la vez en varios hilos y mezcla
el resultado con el original según la selección. Ejemplo con el código fuente en Rust —
[`plugins/examples/wasm-blur/`](../../plugins/examples/wasm-blur/) (desenfoque 1200×900 — unos 0,2 s).

En `plugin.txt`:

```
command.0.menu=Mis/Desenfoque
command.0.function=blur        # nombre de la función en el módulo
command.0.wasm=filter.wasm     # archivo del módulo en el paquete
command.0.margin=32            # márgenes alrededor del mosaico (puntos vecinos), 0..64
command.0.param.0=radius slider 1 32 1 6 Radio, px
```

El módulo exporta:

| Exporta | Qué hace |
|---|---|
| `memory` | memoria del módulo |
| `gs_alloc(bytes: u32) -> u32` | reservar memoria; el programa llama una vez por hilo y mete ahí el mosaico y los parámetros |
| `nombre(píxeles: u32, ancho: u32, alto: u32, parámetros: u32, número: u32)` | procesar el mosaico in situ: RGBA de 8 bits sin premultiplicar, línea por línea; parámetros — una matriz f64 en el orden de los campos del comando |

El mosaico llega con márgenes (`margin`) por todos los lados donde existen en el lienzo; de vuelta se
toma solo la parte interior — por eso el filtro con vecinos no deja costuras. El módulo no debe tener
importaciones (ninguna función del programa, archivos y red), memoria — hasta 256 MB, el número de
pasos por mosaico está limitado: un módulo que se queda en un bucle se detiene.

Compilación del ejemplo en Rust:

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/gs_blur.wasm filter.wasm
```

En el taller: pestaña «Complemento» → «Añadir .wasm…» (o arrastra el archivo `.wasm` a la ventana) —
el módulo entrará en el paquete al guardar y exportar; «▶ Probar en la imagen de muestra» funciona
también para los filtros en WebAssembly.

## Comprobación y actualización

- Los plugins están en la carpeta de ajustes, `plugins/` (botón «Complementos → Abrir carpeta de
  complementos»).
- Un paquete de la carpeta `plugins/dev/` reemplaza al instalado con el mismo `id` y se recarga al
  vuelo cuando cambia el archivo-marca `plugins/dev/.changed`; así trabajará con el plugin el taller
  GrazySAI Studio.
- Nueva versión: sube `version` e instala el paquete otra vez — reemplazará al anterior.