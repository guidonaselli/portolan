---
name: Content Studio
description: Herramienta interna nativa para leer y editar el contenido del juego, con dirección "Atlas": pergamino de día, carta náutica de noche.
colors:
  parchment: "#f3ead6"
  parchment-panel: "#fbf6e9"
  chart-ink: "#1c3150"
  chart-ink-soft: "#4c5c74"
  rule-sand: "#cdbb95"
  edge-sand: "#8a774d"
  route-sepia: "#7d6a45"
  teal: "#0f6b6b"
  ok: "#2f6f4a"
  warn: "#8a5708"
  bad: "#b3402f"
  night: "#0f1b26"
  night-panel: "#162533"
  night-ink: "#e8dfc8"
  night-ink-soft: "#a8b3bd"
  night-rule: "#2f4659"
  night-edge: "#5f7c93"
  night-route: "#b59f72"
  night-teal: "#5fc4bd"
  night-ok: "#6fcf97"
  night-warn: "#e6b450"
  night-bad: "#ff8a78"
typography:
  heading:
    fontFamily: "Constantia"
    fontWeight: 700
    fontSize: "20px"
  body:
    fontFamily: "Calibri"
    fontSize: "14px"
  mono:
    fontFamily: "'Cascadia Code', Consolas"
    fontSize: "12px"
rounded:
  base: "3px"
  palette: "6px"
  pill: "10px"
spacing:
  row: "40px"
  bar: "52px"
  nav: "232px"
  sheet: "380px"
components:
  button:
    backgroundColor: "transparent"
    textColor: "{colors.chart-ink}"
    rounded: "{rounded.base}"
    padding: "6px 12px"
  button-primary:
    backgroundColor: "{colors.teal}"
    textColor: "{colors.parchment-panel}"
    rounded: "{rounded.base}"
    padding: "6px 12px"
  button-pressed:
    backgroundColor: "{colors.chart-ink}"
    textColor: "{colors.parchment}"
  card:
    backgroundColor: "{colors.parchment-panel}"
    rounded: "{rounded.base}"
    padding: "14px 16px"
  grid-row:
    height: "40px"
---

# Design System: Content Studio

Documento derivado del build entregado: la aplicación nativa de escritorio (Rust, eframe/egui, sin webview) en `studio/app/src`. Los tokens viven en `ui/theme.rs` (paletas y tipografías) y `ui/motion.rs` (movimiento); los controles propios en `ui/widgets.rs`; el cascarón en `ui/mod.rs`; las vistas en `ui/home.rs`, `ui/grid.rs`, `ui/sheet.rs`, `ui/graph.rs`, `ui/balance.rs`, `ui/problems.rs` y `ui/palette.rs`. Contrastado con las capturas de `--shots` (siete pantallas en claro y oscuro, en español e inglés). Donde el contrato original difiera, manda el build. La versión web anterior (React y CSS) ya no existe y ninguna regla de este documento depende de ella.

## Overview

**Creative North Star: "El atlas"**

Un atlas de trabajo: el contenido es un territorio y la herramienta es la carta. De día, pergamino cálido con tinta azul marino; de noche, carta náutica azul oscura con tinta crema. Un solo acento (verde azulado) marca lo activo y lo enfocado. Títulos con serif, cuerpo humanista, ids y rutas en monoespaciada. Densidad media-alta: filas de 40 px, tabla virtualizada, ficha lateral.

El fondo del escenario lleva anillos concéntricos muy tenues (`rings` en `ui/mod.rs`, color `ring`, trazo de 1 px, cada 39 px desde el borde inferior derecho), a modo de curvas de nivel. En el grafo, las relaciones son rutas dibujadas sobre la carta y los registros son hitos. La marca (`widgets::brand`) repite el motivo: un anillo de brújula con una apertura arriba a la derecha y una ruta de `accent` que une tres hitos en `ok`, `accent` (el del medio, más grande) y `warn`. La geometría vive en `widgets::MARK` y se repite en `studio/brand/make_icons.py`, que genera `assets/icon-256.png` y `assets/icon.ico` (mosaico oscuro con esquinas redondeadas, como pide un icono de sistema); `main.rs` usa el PNG de icono de ventana y `build.rs` incrusta el ICO en el ejecutable. Nombre: «Content Studio», leyenda «Mapa de contenido» / «Content atlas».

La ventana no tiene marco del sistema: la franja superior de 52 px es la barra de título propia (ver Components).

**Key Characteristics:**
- Dos paletas completas (`LIGHT` y `DARK`, estructura `Pal`); el tema inicial sale de lo guardado ("theme") o, la primera vez, del tema del sistema. El cambio de tema mezcla las dos paletas con `Pal::lerp` en 220 ms, no salta.
- Cada control se pinta a mano con la paleta (`ui/widgets.rs`) y lleva nombre accesible; el estado siempre tiene forma además de color (ver Vocabulario de estado).
- Sin sombras en reposo; la profundidad es tonal (panel sobre fondo) y borde.
- Movimiento corto y funcional; todo colapsa a un cuadro cuando Windows pide menos animación.
- Barras de desplazamiento flotantes (8 px), que no reservan ancho.
- Interfaz en español (idioma fuente) e inglés, alternables desde la barra.

## Colors

Paleta cálida y neutra con un acento frío. Todo se declara una vez en `Pal` (`ui/theme.rs`) y las dos constantes `LIGHT` y `DARK` la rellenan; ninguna vista usa un color suelto.

| Campo de `Pal` | Claro | Oscuro | Uso |
|---|---|---|---|
| `bg` | #f3ead6 | #0f1b26 | fondo del escenario y de la ventana |
| `panel` | #fbf6e9 | #162533 | barra, nav, tarjetas, tabla, ficha |
| `ink` | #1c3150 | #e8dfc8 | texto |
| `soft` | #4c5c74 | #a8b3bd | texto secundario, placeholders, ids |
| `line` | #cdbb95 | #2f4659 | separadores y bordes decorativos |
| `edge` | #8a774d | #5f7c93 | bordes de controles y de nodos (contraste de componente) |
| `accent` | #0f6b6b | #5fc4bd | foco, página actual, enlaces, primario |
| `accent_ink` | #fbf6e9 | #0f1b26 | texto sobre acento |
| `ok` | #2f6f4a | #6fcf97 | paso cumplido |
| `warn` | #8a5708 | #e6b450 | a mano / aviso / "archivos cambiaron" |
| `bad` | #b3402f | #ff8a78 | cortado / error |
| `route` | #7d6a45 | #b59f72 | rutas del grafo y puntos del gráfico |
| `ring` | #0f6b6b14 | #5fc4bd14 | anillos del fondo |
| `scrim` | #2b241673 | #000b | velo de la paleta |

Los tintes del acento se derivan con `tint(color, porcentaje)`: 6 % (fondo tenue), 8 % (hover), 14 a 16 % (pulsado, seleccionado, fila de la paleta), 30 % (selección de texto). Las mezclas entre dos colores usan `mix`.

### Named Rules
**The Edge Rule.** Todo borde de control interactivo (botón, buscador, tabla, nodo, pip) usa `edge`, no `line`. `line` queda para separadores decorativos que no necesitan contraste de componente.

**The One Voice Rule.** El acento verde azulado aparece en foco, página actual, enlaces, botón primario y selección. No se usa para estado de datos (la marca del atlas es la única excepción: lleva un hito de acento junto a `ok` y `warn`).

**The Meaning Colors Rule.** `ok`, `warn` y `bad` significan solo estado de datos o de validación, y nunca viajan solos (ver Vocabulario de estado).

## Typography

Las fuentes se leen de `C:/Windows/Fonts` al arrancar (`theme::install_fonts`) y nunca se empaquetan: sus licencias no viajan. Si una falta, la familia cae a las fuentes integradas de egui.

**Display/Heading:** Constantia negrita (`constanb.ttf`); cursiva (`constani.ttf`) para etiquetas de área y la línea de la marca. Familias `head` y `head-italic`.
**Body:** Calibri (`calibri.ttf`; negrita `calibrib.ttf`), con Segoe UI como segundo recurso. Calibri trae cifras alineadas y tabulares por defecto, que es lo que necesitan tablas y contadores; egui no puede pedir `lnum` ni `tnum` a una fuente, así que Candara y Constantia en cuerpo (cifras de estilo antiguo) se descartaron. La familia `num` apunta a la misma Calibri y marca en el código dónde van cifras.
**Mono:** Cascadia Code (Consolas), para ids, rutas de origen, JSON y la pista "Ctrl K".

**Character:** serif de carta náutica para títulos y nombres de nodo; humanista legible para datos.

### Hierarchy (tamaños reales del build)
- **Título de página** (Constantia 28 px, `widgets::h1`): "Panorama", nombre del área, "Problemas", "Balance".
- **Subtítulo de página** (Calibri 14, `soft`, `widgets::sub`): conteos bajo el título.
- **Sección de página** (Constantia 21 px, `widgets::h2`): "Lo cortado", "Decisiones abiertas", "Áreas".
- **Título de ficha** (Constantia 20 px) y **título de barra** (Constantia 17 px, nombre de la app y barra del grafo).
- **Subtítulo de sección** (Constantia 16 px, con filete inferior de `line`, `widgets::h3`): secciones de la ficha.
- **Etiqueta de área** (Constantia cursiva 15 px, `soft`): "Áreas", "Seguimiento" en la nav. La línea de la marca va en cursiva 12 px.
- **Cifra de tarjeta** (Calibri 28 px): la cantidad; rótulo de tarjeta 14 px en `soft`.
- **Cuerpo** (14 px) y **secundario** (12 a 13 px): cabecera de tabla 14 negrita, cifras de insignias y de la columna de problemas 13, leyenda 12.5, botones pequeños 13.
- **Nombre de nodo** (Constantia 13 px por el zoom, mínimo 11); **línea de tipo** del nodo 11.5 px por el zoom, mínimo 10.
- **Mono** (12 px; editor 12.5; "Ctrl K" 11).

## Layout

Cascarón (`ui/mod.rs`): barra superior de 52 px, nav lateral de 232 px (márgenes de 12 px), escenario flexible y ficha opcional a la derecha. La ficha es un panel del diseño, no una capa flotante: mide 380 px y, al abrirse, estrecha el escenario (el ancho anima 220 ms; el contenido conserva su ancho completo y entra deslizándose desde el borde, sin reflujo). Escenario con margen 28/24 px; el grafo va a sangre (margen 0).

Ventana inicial de 1360 por 860 px y mínima de 900 por 560. No hay puntos de ruptura: el diseño responde a la anchura del escenario.

Ritmo: huecos de 8, 12, 14, 18 y 26 px sin escala formal; hueco de 8 px en la fila y 6 px entre elementos por defecto. Tarjetas del panorama de 108 px de alto en cuadrícula de `floor((ancho + 14) / 264)` columnas con 14 px de hueco. Tabla: cabecera 36 px, filas 40 px virtualizadas (`show_rows`), columnas `84 px · nombre 1.8fr (mínimo 160) · hasta 3 columnas variables (mínimo 80) · estado 84 px · problemas 64 px`, separadas 8 px; las columnas variables se eligen por tener más de un valor distinto y se descartan cuando el escenario estrecho (ficha abierta) dejaría al nombre bajo su mínimo. El grafo re-encuadra a lo visible del escenario cuando éste cambia de tamaño, salvo que la persona haya movido la cámara.

## Elevation & Depth

Plano y tonal. Panel (`panel`) sobre fondo (`bg`) más bordes; sin sombra en reposo ni en menús desplegables (`popup_shadow` nula). Sombra solo como respuesta o capa flotante:
- **Hover de tarjeta**: sube 2 px y se pinta un halo de acento al 10 % desplazado 5 px hacia abajo.
- **Paleta**: sombra de ventana (desplazamiento 18, desenfoque 48, negro al 75 % en oscuro y al 43 % en claro) sobre el velo `scrim`.
- **Nodo actual del grafo**: halo de 6 px de acento al 28 % y escala 1.12.

**The Flat-By-Default Rule.** Una superficie nueva no lleva sombra en reposo.

## Shapes

Radio base de 3 px en botones, campos, tarjetas, tabla, filas de nav, avisos y ficha; 6 px en la paleta y ventanas flotantes; 15 px (píldora completa) en el buscador de la barra; 10 px en insignias; círculo en pips y nodos. Bordes de 1 px (2 px en el campo de la paleta y en campos enfocados). Marca de página actual: barra de 3 px de acento en el borde izquierdo de la nav. Los botones de ventana son rectángulos planos sin radio de 46 px de ancho.

## Vocabulario de estado

Cada registro con recorrido tiene seis pasos (escrita, completable, cargada, ofrecida por NPC, soporte del cliente, probada en vivo). Tres estados por paso, distinguibles sin color:

| Estado | Pip (lista y nodo) | Nodo del grafo | Fila de la ficha |
|---|---|---|---|
| sí (`Step::Yes`) | círculo lleno `ok` | anillo sólido `ok` | tilde + "sí" |
| no, cortado (`Step::No`) | círculo con diagonal tachada `bad` | anillo discontinuo `bad` (ocho arcos); la ruta se vuelve discontinua `bad` | cruz + "no" |
| a mano, sin evidencia (`Step::Hand`) | círculo hueco `warn` | anillo punteado `warn` (doce puntos) | círculo + "a mano" |

El nodo toma el peor estado de sus pasos (cortado > a mano > entero). Registros sin recorrido (por ejemplo NPC o ítems sin estado) usan anillo `edge` sólido. Un grupo de pips se expone como etiqueta accesible "N de M pasos" y su ayuda emergente lista cada paso con su estado (`widgets::pips`). "A mano" no cuenta como cortado. Severidad de problemas: insignia con texto ("error" o "aviso") en contorno de píldora, más una barra izquierda de 3 px (`bad` o `warn`); en la ficha, el renglón lleva además un fondo del color al 8 %.

## Motion

Presupuesto: entradas de 220 a 300 ms con una sola curva de salida, interacciones de 120 a 200 ms. La curva es `motion::out`, cubic-bezier(.23, 1, .32, 1), aplicada a todo (`motion::flag` para estados booleanos, `motion::since` para entradas que arrancan en un instante); el valor guardado es lineal para que una reversión a medio camino continúe desde donde está.

| Elemento | Duración | Dónde |
|---|---|---|
| Cambio de vista (opacidad del escenario) | 220 ms | `mod.rs` |
| Cambio de tema (mezcla de paletas `Pal::lerp`) | 220 ms | `mod.rs` |
| Tarjetas de panorama | 260 ms, escalonadas 30 ms por índice (hasta 6) | `home.rs` |
| Medidor de tarjeta | 500 ms, retraso 100 ms más 30 ms por índice | `home.rs` |
| Barras de cortes | 500 ms | `home.rs` |
| Ficha (ancho del panel / aparición del contenido) | 220 ms / 220 ms | `mod.rs`, `sheet.rs` |
| Paleta: velo y panel, subida de 8 px | 180 ms | `palette.rs` |
| Aviso efímero, subida de 8 px | 200 ms | `mod.rs` |
| Nodo del grafo, subida de 6 px | 300 ms | `graph.rs` |
| Ruta dibujada (se traza de origen a destino; la cortada aparece con fundido) | 550 ms | `graph.rs` |
| Cámara del grafo (encuadre) | 380 ms | `graph.rs` |
| Atenuado de lo íntegro con "Solo lo cortado" | 250 ms | `graph.rs` |
| Marca de nav actual | 240 ms | `mod.rs` |
| Botón: pulsado, `scale(.97)` | 120 ms | `widgets.rs` |
| Hover de botones, nav, tarjetas, nodos y buscador | 160 ms | varios |
| Hover y selección de fila de tabla | 140 ms | `grid.rs` |
| Hover de enlace (subrayado), de botón de ventana | 120 ms | `widgets.rs` |

La ruta de la marca se traza una vez al arrancar (550 ms, tras 100 ms de espera): el trazo avanza del primer al último hito y cada hito aparece al ser alcanzado.

**Reduced motion.** `motion::system_prefers_reduced` lee el ajuste de Windows "mostrar animaciones" (`SPI_GETCLIENTAREAANIMATION`); apagado significa movimiento reducido. Se lee al iniciar y se vuelve a leer cada 3 s. Con el movimiento reducido toda duración pasa a 1 ms y los retrasos a 0, el trazo de la marca queda dibujado entero y `animation_time` de egui queda en 0. La cámara del grafo usa la misma `motion::since`, así que también colapsa. Las rutas quedan dibujadas y los estados siguen legibles porque no dependen del movimiento. En sistemas que no son Windows no se pide reducción.

## Components

Inventario (todos en `studio/app/src/ui`):

- **Barra de título propia** (`mod.rs`, `bar`): franja de 52 px con filete inferior `line`. A la izquierda, la marca del atlas, el nombre "Content Studio" en Constantia 17 con un subrayado de acento del ancho del nombre, y la etiqueta "Mapa de contenido" en cursiva. Al centro, el buscador en píldora de 320 por 30 px (icono de lupa, "Buscar…", pista mono "Ctrl K"; abre la paleta). A la derecha, de dentro afuera: Recargar (o "Los archivos cambiaron: recargar" con borde `warn` tras un evento de cambio en disco), alternar tema, alternar idioma (botón con el código del idioma activo, ES o EN) y los botones de ventana planos de 46 px: minimizar, maximizar o restaurar y cerrar; cerrar se tiñe de `bad` al pasar el puntero. Toda la franja arrastra la ventana, el doble clic maximiza o restaura, y los bordes de 5 px son tiradores de redimensión (`resize_edges`) mientras la ventana no esté maximizada.
- **Nav de áreas** (`mod.rs`, `nav`): filas de 36 px con icono de trazo de 18 px, contador en cifras y marca izquierda de 3 px con tinte de acento en la página actual (texto en negrita). Orden: Panorama; "Áreas" con las áreas con recorrido primero; "Seguimiento" con Balance y Problemas.
- **Botón** (`widgets::button`): transparente, borde `edge`, 3 px, 6/12 px de relleno, alto mínimo 28. Hover (tinte 8 % y borde a acento). Variantes: `Kind::Primary` (relleno acento), `Kind::On` (relleno `ink`, texto `bg`) para filtros de alternancia, deshabilitado al 50 %. Versión mini de 13 px para acciones dentro de filas.
- **Botón de icono** (`widgets::icon_button`): cuadrado de 32 px, mismos bordes; su nombre es lo que lee un lector de pantalla y también la ayuda emergente.
- **Tarjeta de panorama** (`home.rs`): cifra grande, rótulo, medidor de 4 px; es un enlace entero.
- **Barras de cortes** (`home.rs`): pista de 8 px en `line`, relleno `bad`, y cifra "n/total" al lado.
- **Tabla virtualizada** (`grid.rs`): cabecera con columnas ordenables (flecha arriba o abajo junto al título activo), filas de 40 px con tinte de acento en hover y selección, filtro de texto, alternancias "Solo lo cortado" y "Con problemas", leyenda de pips. Una celda recortada muestra su texto completo en la ayuda emergente.
- **Pips y leyenda** (`widgets.rs`, `grid::legend`): ver Vocabulario de estado.
- **Ficha lateral** (`sheet.rs`): título con id y botón de cerrar, recorrido por pasos (con "Confirmar sí" para los pasos a mano de una quest), problemas, datos, fuente y arte, relaciones con enlaces, origen (ruta y bytes) y editor.
- **Editor** (`sheet.rs`): campos rápidos para escalares únicos, área JSON mono con borde `bad` si no es válido, Ver cambios, Guardar (bloqueado hasta ver cambios y sin errores nuevos), Descartar, diff con `-` y `+` en `bad` y `ok`.
- **Paleta de búsqueda** (`palette.rs`): capa modal de 620 px como máximo sobre el velo `scrim`, campo con filete inferior de acento de 2 px, hasta 12 resultados de 36 px con icono del tipo.
- **Grafo** (`graph.rs`): vecindad de un registro (profundidad 1 a 3, máximo 120 nodos) con diseño de izquierda a derecha; los requisitos quedan a la izquierda de lo que desbloquean; cada nodo es un anillo de estado sobre un disco de `panel` con el nombre, la línea de tipo y los pips debajo, dentro de una celda de 176 px; rutas curvas, las no encadenadas ("minor") más finas y al 60 %; "Solo lo cortado" atenúa lo íntegro; arrastre mueve la cámara, rueda y pellizco hacen zoom (0.15 a 2.5), y hay botones de acercar, alejar y encuadrar todo; lista equivalente plegable abajo a la derecha.
- **Problemas** (`problems.rs`): filtro, alternancia por severidad, filas con barra izquierda, insignia y enlace al registro; paginado de 150 y "Mostrar más" de 300 en 300.
- **Balance** (`balance.rs`): ver Vistas agregadas.
- **Avisos**: banner de error en `mod.rs` (relleno de `panel` mezclado un 14 % con `bad`, borde `bad`; con Reintentar y Cerrar), aviso efímero (fondo `ink`, texto `bg`, abajo al centro, con Cerrar), estados vacíos como nota centrada.
- **Iconos** (`icons.rs`): trazos propios de polilíneas dibujadas con el pincel, de 18 px en nav y botones y 14 a 16 px en marcas y botones de ventana; siempre con un nombre accesible o texto al lado. Sin fuente de iconos ni imágenes.

## Internacionalización

El español es el idioma fuente: cada texto de interfaz se escribe en español en el código y pasa por `tr()` (o `tf()` si lleva `{}` que se rellenan en orden), definidos en `core/i18n.rs`. El inglés sale de la tabla `EN` de `core/strings.rs`, buscada por la frase en español; un texto sin entrada se muestra en español. Un test (`every_literal_passed_to_t_is_in_the_table`) recorre el código y falla si algún literal de `tr` o `tf` no está en la tabla, y otro verifica que no haya duplicados ni entradas vacías y que los `{}` coincidan. El idioma se alterna desde la barra, se guarda ("lang") junto con el tema y, la primera vez, se toma del idioma de la interfaz de Windows. Los nombres de contenido (títulos, ids, claves) no se traducen: son datos.

## Accessibility Rules

La interfaz se pinta con egui y se expone con AccessKit: cada control pintado a mano declara su rol y nombre con `widget_info` (botón, enlace, etiqueta, campo de texto, indicador de progreso).

- **Contraste de control**: bordes de controles y nodos en `edge` (no `line`), en ambos temas.
- **Estado no solo por color**: forma del pip y del anillo, texto en ficha y leyenda, nombre accesible "N de M pasos" y ayuda emergente en los pips.
- **Nombres**: todo botón de icono lleva nombre (también como ayuda emergente); los botones de ventana se llaman Minimizar, Maximizar o Restaurar y Cerrar ventana; la fila de la nav y la de la tabla se anuncian como botón con su estado de selección; la barra de cortes es un indicador de progreso con "paso, n de total".
- **Foco**: anillo de acento de 2 px separado 2 px por fuera (`widgets::focus_ring`); en filas de tabla, 2 px por dentro; en campos de texto, borde de 2 px de acento; el campo de la paleta lo muestra como filete inferior de acento.
- **Teclado**: `Ctrl+K` abre y cierra la paleta; en la paleta, flechas mueven, Enter abre, Esc o un clic fuera cierran; Esc cierra la ficha si no hay paleta; `Alt+Izquierda` vuelve a la vista anterior (historial de hasta 100 pasos); F12 guarda la captura del cuadro. Filas, tarjetas y nodos son enfocables y se activan por teclado.
- **Cursor**: mano en todo lo que se pulsa.
- **Cámara del grafo**: se encuadra con relleno de 36 % (1.36) y zoom entre 0.3 y 1.1 al cambiar registro, profundidad o cantidad de nodos, y al cambiar el tamaño del escenario mientras la persona no haya movido la cámara; un clic en un nodo abre su ficha, un doble clic recentra el grafo en él.
- **Equivalente textual**: el grafo ofrece una lista plegable con los mismos nodos y su condición "cortada"; el gráfico de Balance, dos tablas plegables con los mismos datos.
- **Movimiento reducido**: ver Motion.

## Do's and Don'ts

**Do**
- Definir color nuevo como campo de `Pal` en `LIGHT` y `DARK`, y comprobarlo contra `panel` y `bg`; las vistas leen siempre `env.p`, que ya viene mezclado para el cambio de tema.
- Dar a todo estado nuevo una forma propia además del color.
- Pasar todo texto de interfaz por `tr()` o `tf()` y añadir su versión en inglés a `core/strings.rs`.
- Dar a todo control nuevo rol y nombre accesibles; a un botón de icono, además, ayuda emergente.
- Animar con `motion::flag` y `motion::since` (nunca con tiempos propios), para que el movimiento reducido las colapse.
- Usar `edge` en bordes de controles.

**Don't**
- No usar `ok`, `warn` o `bad` como decoración ni como único indicador.
- No añadir sombras en reposo ni acentos de otro color.
- No animar por encima de 550 ms ni dejar movimiento sin su reducción.
- No empaquetar fuentes: se cargan de `C:/Windows/Fonts` con la cadena de respaldo de egui.
- No usar cifras de estilo antiguo en cuerpo ni en cifras (Candara, Constantia): quedan solo para titulares.

## Known Gaps (el build las lleva; no son reglas)

- La ficha muestra claves crudas (`requiredLevel`, `titleKey`) y los nombres de campo de la tabla vienen de `humanize`; los datos del contenido no se traducen.
- Sin escala de espaciado formal; el ritmo es de valores sueltos.
- Texto de nodo del grafo en 11.5 px (mínimo 10) y leyenda a 12.5 px: por debajo del cuerpo.
- El diagrama de Balance se expone a AccessKit como una imagen con su resumen (qué contra qué, rangos); los puntos individuales siguen solo en las tablas plegables.
- Movimiento, revisión desde el código (sin video): al recentrar el grafo con doble clic los nodos que sobreviven saltan a su nueva posición mientras la cámara viaja; la salida de `flag` usa la curva de entrada invertida (trade-off de continuidad: una reversa a mitad de camino no salta); cambiar entre áreas (lista a lista) no hace fundido; la paleta y el aviso se cierran de golpe; guardar dos veces seguidas no da señal visible.
- Los campos de texto, selectores y plegables son controles de egui con el estilo de `theme::apply`, no pintados a mano.
- Revisión de capturas: las siete vistas en claro y oscuro, en español e inglés (`--shots`); no se verificó contraste calculado ni teclado en vivo.

## Vistas agregadas después del primer registro

- **Balance** (`balance.rs`): gráfico de dispersión pintado sobre `panel` (borde `line`), ejes en `edge`, registros como puntos `route` al 60 % con borde `panel`, promedio por valor en `accent` de 2 px con halo `panel` de 5 px; el punto bajo el puntero crece y pasa a borde de acento, con ayuda en `ink` sobre `bg`; leyenda debajo; los extremos (más de 3 veces el percentil 95 del eje Y) se ocultan por defecto y el contador lo dice; el equivalente es un plegable con dos tablas (promedio por valor y cada registro). Selectores de tipo y ejes, hasta 4000 puntos.
- **Fuente y arte** (`annotations` en `sheet.rs`): selector de tipo de fuente, referencia y botón "Citar"; el botón se bloquea sin referencia cuando el tipo la exige y una línea de ayuda dice por qué; los estados de arte (Falta, Provisorio, Final) son botones de alternancia (`Kind::On` en el activo).
- **Decisiones abiertas** (`decisions` en `home.rs`): bloque sobre "Áreas" con los conteos por situación del backlog como botones, que abren la lista del backlog.
- Iconos propios para backlog, sistemas, eventos, calendario y fuentes citadas.
