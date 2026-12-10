> Documentación principal en inglés: [README.md](README.md).

# MST — Multiscreen Screenshot Tool

> Herramienta de captura de pantalla "todo en uno" para Wayland: selecciona,
> anota y exporta sin encadenar binarios externos.

MST congela la pantalla, permite seleccionar una región o los límites de una
ventana, abre un editor con anotaciones y exporta al portapapeles, a un archivo o
a ambos. Es un workspace de Rust con una interfaz de línea de comandos y una GUI
nativa de Wayland.

- **Tres modos de captura**: región, límites de ventana y escritorio completo
  (todos los monitores).
- **Selección congelada real**: la capa muestra la captura de verdad, no un
  rectángulo transparente.
- **Editor integrado**: rectángulo, elipse, flecha, difuminado, lápiz, pasos
  numerados, texto y recorte, con color, grosor, deshacer/rehacer y ajuste a
  bordes.
- **Consciente de varios monitores**: detecta la salida activa por IPC del
  compositor cuando está disponible y, si no, usa la salida más grande.
- **Portapapeles que sobrevive al cierre**: un proceso auxiliar mantiene la
  imagen en el portapapeles de Wayland después de cerrar MST.
- **Sin daemon**: nada corre en reposo. El pico de memoria de una captura sin
  editor se midió en ~20 MB durante el desarrollo; tómese como indicación, no
  como garantía.

## Capturas

![Editor de MST con un rectángulo, una flecha, un paso numerado y texto sobre una captura de demostración](assets/screenshots/mst-editor.png)

<p align="center"><sub>El editor: rectángulo, flecha, paso numerado y texto sobre una captura congelada.</sub></p>

![Selección de región de MST: el área seleccionada queda brillante y el resto atenuado](assets/screenshots/mst-selection.png)

<p align="center"><sub>Selección de región sobre una imagen congelada: el área elegida queda brillante.</sub></p>

![Captura de escritorio completo de MST en dos salidas 4K](assets/screenshots/mst-multi-monitor.png)

<p align="center"><sub>Captura de escritorio completo en dos salidas (`mst -f`).</sub></p>

Las capturas se tomaron en Umbriel con un fondo de demostración neutro; no
muestran datos personales. En [assets/screenshots/README.md](assets/screenshots/README.md)
se explica cómo se generaron.

## Documentación

| Documento | Contenido |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | Crates, flujo captura → edición → exportación, IPC de compositores |
| [DEVELOPMENT.md](DEVELOPMENT.md) | Compilar, ejecutar, probar, diagnóstico |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Ramas, commits, expectativas de PR |
| [ROADMAP.md](ROADMAP.md) | Estado real, limitaciones y dónde hace falta ayuda |
| [SUPPORT.md](SUPPORT.md) | Dónde preguntar y qué incluir |
| [SECURITY.md](SECURITY.md) | Archivos, datos temporales, sobrescrituras, reporte |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Normas de convivencia |
| [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) | Fuentes y licencias de dependencias |
| [GITHUB.md](GITHUB.md) | Configuración prevista del repositorio, reglas y proceso de release (sin aplicar) |

README en inglés: [README.md](README.md).

## Modos de captura

```bash
mst -r                 # seleccionar una región sobre una captura congelada
mst -w                 # seleccionar los límites de una ventana
mst -w --auto          # pedir al compositor la ventana enfocada
mst -f                 # capturar todos los monitores a la vez
mst --list-outputs     # listar salidas y salir
```

Exactamente un modo es obligatorio. `--region` y `--window` pueden limitarse a
una salida con `--output NOMBRE`.

### Modos de salida

| Opción | Efecto |
|---|---|
| `-c`, `--clipboard` | Copiar el resultado al portapapeles de Wayland |
| `-s`, `--save RUTA` | Escribir un PNG en `RUTA` |
| `--no-editor` | Omitir el editor y exportar la captura cruda |

Con editor, si no se indica `-c` ni `-s`, el resultado se escribe en
`mst_YYYYmmdd_HHMMSS.png` en el directorio actual. Con `--no-editor` y sin
ninguna de las dos opciones, no se escribe ni se copia nada.

`--save` **sobrescribe un archivo existente** sin preguntar. Usa una ruta nueva
si quieres conservar el anterior.

### Modificadores

| Opción | Efecto |
|---|---|
| `-d`, `--delay SEGUNDOS` | Esperar antes de capturar |
| `--output NOMBRE` | Limitar la captura de región/ventana a una salida |
| `--auto` | Con `-w`: detectar la ventana enfocada por IPC del compositor |

## Editor

Herramientas: rectángulo, elipse, flecha, difuminado (el grosor gradúa la
intensidad), lápiz, paso numerado, texto y recorte. Color y grosor son
ajustables. `Ctrl+Z` / `Ctrl+Shift+Z` (o `Ctrl+Y`) deshacen y rehacen. `Enter`
confirma y exporta, `Esc` cancela. `Shift` fija proporciones, `Alt` dibuja desde
el centro, y el crosshair con ajuste a bordes ayuda a llegar al píxel exacto.

El editor es una ventana `egui` a pantalla completa sin bordes con `app_id =
io.github.betofin1400.mst.editor`. Nunca escribe en disco: devuelve el PNG a la
CLI, que decide dónde va.

## Instalación

### Desde el código

```bash
git clone <url-del-repositorio>
cd mst
cargo build --release
./scripts/install.sh
```

`scripts/install.sh` compila, ejecuta las pruebas en release e instala el binario
en `~/.cargo/bin` (se puede cambiar con `MST_PREFIX`). Avisa si hay otro `mst`
antes en `PATH`, que es el clásico problema de "depuro una compilación y ejecuto
otra".

> El repositorio aún no es público. La URL de clonado se completará cuando lo sea.

### Requisitos

- Rust stable **1.85+** (`edition = "2024"`).
- Un compositor Wayland con `zwlr_screencopy_manager_v1` para capturar y
  `wlr-layer-shell` para la capa de selección.
- **Arch / CachyOS**: `libxkbcommon`, `libwayland`
- **Fedora**: `libxkbcommon-devel`, `libwayland-devel`
- **Debian / Ubuntu**: `libxkbcommon-dev`, `libwayland-dev`

Hace falta un compilador de C por una dependencia de build; `cmake` no. Las
fuentes se embeben al compilar.

### Atajo en tu compositor

No fijes `--output`: deja que MST lo detecte, así el atajo sobrevive a cambios de
topología.

**Niri** (`~/.config/niri/config.kdl`):

```kdl
binds {
    Print { spawn "mst" "-r"; }
}
```

**Sway / Hyprland**: líneas `exec` / `exec,` equivalentes apuntando a `mst`.

## Compatibilidad

`detect_active_output` prueba en este orden:

| Orden | Compositor | Detección de salida | Ventana enfocada | Estado |
|---|---|---|---|---|
| 1 | Umbriel | `UMBRIEL_SOCKET` + `umbriel --json` | geometría por IPC | Probado manualmente |
| 2 | Mango | `mmsg` | geometría por IPC | Probado manualmente |
| 3 | Niri | `niri msg --json` | `screenshot-window` nativo | Probado manualmente |
| 4 | Hyprland | `hyprctl` | geometría por IPC | Probado manualmente |
| 5 | Sway | `swaymsg` | geometría por IPC | Implementado, sin verificar |

La captura solo necesita `zwlr_screencopy_manager_v1`, que ofrecen los
compositores basados en wlroots. Lo que varía es la detección de la salida y de
la ventana enfocadas. Si tu compositor no está en la lista, pruébalo y cuéntalo:
"compila y captura" es información útil; "soportado" exige uso real.

El selector de región asume escala de salida = 1; el escalado fraccional no está
resuelto en el cálculo del composite. `mst -f` usa el rectángulo envolvente del
layout, así que con salidas de alturas distintas el área bajo la más baja queda
transparente en el PNG.

## Estado

`0.1.0`, en desarrollo. Las doce fases de implementación están completas y
probadas funcionalmente en sesiones reales de Wayland en **Umbriel, Mango, Niri
y Hyprland**. Sway está implementado pero no verificado. No hay pruebas
automatizadas de integración con compositores; las comprobaciones anteriores son
manuales.

## Contribuciones

Los informes de errores, los reportes de compositores y los pull requests son
bienvenidos. Lee primero [CONTRIBUTING.md](CONTRIBUTING.md); al participar
aceptas el [Código de Conducta](CODE_OF_CONDUCT.md). Las dudas de uso van a
[SUPPORT.md](SUPPORT.md) y los problemas de seguridad siguen
[SECURITY.md](SECURITY.md).

## Licencia

MIT. Los avisos de terceros —fuentes embebidas por egui y las tres Noto, la
declaración IJG y la atribución de grim-rs— están en
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). El inventario generado de
dependencias es [THIRD_PARTY_LICENSES.html](THIRD_PARTY_LICENSES.html).

---

## English

The English README is [README.md](README.md).
