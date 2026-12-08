# tasks_app

Gestor de tareas de escritorio, ligero y nativo, escrito en Rust con
[egui/eframe](https://github.com/emilk/egui). Inspirado en Super Productivity y
Microsoft To Do, pero sin Electron: un único binario que arranca al instante.

Las tareas se guardan en **archivos Markdown de texto plano**, así que se pueden
leer y editar a mano con cualquier editor.

| Tema oscuro | Tema claro |
|:-----------:|:----------:|
| ![Tema oscuro](docs/capturas/tema-oscuro.png) | ![Tema claro](docs/capturas/tema-claro.png) |

## Estado

Lista de tareas del día con subtareas, edición, sonido al completar, fecha y hora
con zona horaria en cada tarea, archivo de completadas y temas oscuro/claro
animados. Ver [PLAN.md](PLAN.md) para las siguientes fases.

## Requisitos (Ubuntu / Debian)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
sudo apt install build-essential pkg-config libasound2-dev libxkbcommon-dev libwayland-dev libfontconfig1-dev
```

## Instalar como aplicación

Compila e instala para tu usuario (sin sudo): binario en `~/.local/bin`, icono y
lanzador `.desktop`. Después aparece como **Tareas** en el buscador de aplicaciones.

```bash
./scripts/install.sh
```

Para actualizar tras cambiar el código, vuelve a ejecutar `./scripts/install.sh`.
Para quitarla (tus tareas no se borran): `./scripts/uninstall.sh`.

## Desarrollo

```bash
cargo run --release
```

Para revisar el diseño sin tocar tus tareas, se puede abrir con otra carpeta de
datos y guardar una captura automática (la app se cierra sola tras capturar):

```bash
TASKS_APP_DIR=./ejemplos TASKS_APP_SCREENSHOT=/tmp/captura.ppm cargo run --release
```

Tests:

```bash
cargo test
```

### Atajos en la interfaz

| Acción              | Cómo                                         |
|---------------------|----------------------------------------------|
| Añadir tarea        | Tecla `A` o botón `+` (arriba a la derecha), escribir y `Enter`; `Esc` cierra |
| Añadir subtarea     | Botón `+` de la tarea, escribir y `Enter`    |
| Cancelar subtarea   | `Esc`                                        |
| Editar título       | Doble clic en el título o botón `✏`; `Enter` o clic fuera guarda, `Esc` cancela |
| Cambiar tema        | Botón sol/luna o tecla `T` (se recuerda en `ajustes.conf`) |
| Completar           | Checkbox, suena un «ding» (completar una tarea completa sus subtareas) |
| Borrar              | Botón `✖`                                     |

## Dónde se guardan las tareas

Por defecto en `$XDG_DATA_HOME/tasks_app/` (normalmente
`~/.local/share/tasks_app/`). Se puede cambiar con la variable de entorno
`TASKS_APP_DIR`:

```bash
TASKS_APP_DIR=./ejemplos cargo run
```

### Archivos

| Archivo           | Contenido                                                        |
|-------------------|------------------------------------------------------------------|
| `hoy.md`          | Tareas de hoy, pendientes y hechas                                |
| `completadas.md`  | Histórico: el botón «Mover tareas hechas al archivo» agrega aquí las hechas, bajo un encabezado con la fecha y hora en que se archivaron. Nunca se borra nada |

### Formato

Cada tarea es un ítem de checklist Markdown; las subtareas van indentadas con 2
espacios. Cada tarea guarda cuándo se creó y, si está hecha, cuándo se completó,
con hora, desfase UTC y zona horaria
([RFC 9557](https://www.rfc-editor.org/rfc/rfc9557)):

```markdown
# Hoy

- [ ] Presentación de minería (creada:: 2026-12-07T09:00:00-03:00[America/Santiago])
  - [ ] Hacer presentación (creada:: 2026-12-07T09:01:10-03:00[America/Santiago])
- [x] Trabajo minería (creada:: 2026-12-06T18:00:00-03:00[America/Santiago]) (completada:: 2026-12-07T11:15:42-03:00[America/Santiago])
```

```markdown
# Completadas

## Archivadas el 2026-12-07T20:30:00-03:00[America/Santiago]

- [x] Trabajo minería (creada:: …) (completada:: 2026-12-07T11:15:42-03:00[America/Santiago])
```

Los campos de fecha son opcionales: una tarea escrita a mano como `- [ ] Tesis`
funciona igual. En la app, al pasar el mouse por el título se ven las fechas; las
tareas hechas muestran la hora de completado a la derecha.

La app reescribe el archivo al guardar: solo se conservan las líneas de tareas
(`- [ ]` / `- [x]`); cualquier otro texto se descarta.

## Estructura del proyecto

```
tasks_app/
├── Cargo.toml
├── PLAN.md          # hoja de ruta por fases
├── assets/          # icono de la app
├── docs/capturas/   # capturas usadas en este README
├── ejemplos/        # datos de ejemplo en Markdown
├── scripts/         # install.sh / uninstall.sh
└── src/
    ├── main.rs      # arranque de la ventana
    ├── app.rs       # interfaz (egui)
    ├── model.rs     # modelo de tarea
    ├── sound.rs     # ding al completar (sintetizado con rodio)
    ├── theme.rs     # paletas oscura/clara, estilos de egui y fuente Inter
    ├── widgets.rs   # fondo, checkbox redondo, iconos y botones dibujados a mano
    └── storage.rs   # lectura/escritura de Markdown
```
