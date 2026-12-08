# Plan de desarrollo

Objetivo: una app de tareas nativa (Rust + egui), sin Electron, con las tareas en
archivos Markdown de texto plano.

## Decisiones de base

- **GUI:** `eframe`/`egui`. 100 % Rust, un solo binario, funciona en Wayland y X11.
- **Datos:** Markdown con checklists (`- [ ]` / `- [x]`), subtareas indentadas con
  2 espacios. Escritura atómica (archivo temporal + `rename`) para no corromper
  datos si la app se cierra a mitad de guardado.
- **Ubicación de datos:** `$XDG_DATA_HOME/tasks_app/`, configurable con `TASKS_APP_DIR`.
- **Arquitectura:** `model` (datos puros) / `storage` (parseo y disco, con tests) /
  `app` (UI). La UI recoge acciones durante el dibujado y las aplica al final del
  frame, así se evitan problemas de préstamos y cada cambio se guarda una vez.

## Fase 1 — MVP ✅ (en curso)

- [x] Ventana con tema oscuro y tarjetas al estilo Super Productivity
- [x] Añadir tareas (campo superior + Enter)
- [x] Añadir subtareas a una tarea
- [x] Completar tareas y subtareas con checkbox (completar el padre completa los hijos)
- [x] Sección plegable «Tareas hechas (n)»
- [x] Borrar tareas y subtareas
- [x] Guardar/cargar `hoy.md` en Markdown
- [x] Tests del parser/serializador

## Fase 2 — Sensación de app «de verdad»

- [x] Sonido al completar una tarea (`rodio`, ding sintetizado en memoria, sin archivos)
- [x] Botón `+` y atajo `A` para añadir tareas
- [x] Instalable como app del sistema (`scripts/install.sh`)
- [x] Editar el título con doble clic (o botón ✏)
- [x] Fecha y hora con zona horaria (`jiff`, RFC 9557) de creación y completado en cada tarea
- [x] Botón «Mover tareas hechas al archivo» → `completadas.md`, agrupadas por fecha de archivado
- [ ] Recargar automáticamente si el archivo cambia fuera de la app (`notify`)
- [ ] Reordenar tareas arrastrando

## Fase 2.5 — Diseño y calidad de vida

Hecho:

- [x] Rediseño morado/rosa con tema **oscuro y claro** (botón sol/luna o tecla `T`;
      se recuerda en `ajustes.conf`, y la primera vez sigue el tema del sistema)
- [x] Cambio de tema animado (la paleta se interpola)
- [x] Fondo con degradado y luces difusas; tarjetas con sombra que se elevan al pasar el mouse
- [x] Checkbox redondo con relleno degradado, rebote y check dibujado trazo a trazo
- [x] La tarea completada se queda un instante en su sitio y luego pasa a «Completadas» con fundido
- [x] Tareas nuevas aparecen con fundido; iconos de editar/borrar/subtarea solo al pasar el mouse
- [x] Cabecera con saludo y fecha («Buenas tardes · martes 8 de diciembre»)
- [x] Barra de progreso del día animada y mensaje «¡Todo listo por hoy!»
- [x] Fuente Inter (si está instalada) y estado vacío con instrucciones

Propuestas (pocas, para hacerla más amena):

- [ ] **Deshacer**: aviso «Tarea borrada · Deshacer» durante unos segundos (y `Ctrl+Z`)
      tras borrar o archivar
- [ ] **Teclado completo**: `↑/↓` para moverse entre tareas, `Espacio` completa,
      `E` edita, `Supr` borra, `S` añade subtarea
- [ ] **Celebración** al completar todas las tareas del día (confeti corto + sonido distinto)
- [ ] **Notas** en una tarea: un texto opcional bajo el título (se guarda como línea indentada)
- [ ] **Sonido configurable**: activar/desactivar y volumen desde un menú de ajustes

## Fase 3 — Proyectos y «Mi día»

- [ ] Barra lateral con proyectos: un archivo por proyecto en `proyectos/`
      (p. ej. `proyectos/universidad.md`, `proyectos/materia-x.md`)
- [ ] `general.md` como bandeja de entrada de tareas sin proyecto
- [ ] Vista «Hoy» al estilo Microsoft To Do: tareas marcadas para el día, de cualquier proyecto
- [ ] Al cambiar de día, las tareas de «Hoy» no completadas vuelven a su origen
      (o a `general.md`) y se pueden volver a añadir a «Hoy» con un botón
- [ ] Guardar la fecha de «Hoy» en un archivo de estado (`estado.toml`)

## Fase 4 — Pulido

- [ ] Imagen de fondo configurable
- [ ] Atajos de teclado (nueva tarea, navegar, completar)
- [ ] Archivo de configuración (`config.toml`): carpeta de datos, sonido on/off, tema
- [ ] Empaquetado: `.desktop` + icono, `cargo install --path .`

## Ideas para más adelante

- Fechas límite y recordatorios
- Contador de tiempo por tarea (como Super Productivity)
- Sincronización vía la propia carpeta (Syncthing/Git), que funciona gratis por usar texto plano
