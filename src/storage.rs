//! Lectura y escritura de listas de tareas en Markdown.
//!
//! Formato (las fechas son RFC 9557: hora, desfase UTC y zona horaria IANA):
//! ```markdown
//! - [ ] Tarea (creada:: 2026-12-07T12:46:03-03:00[America/Santiago])
//!   - [x] Subtarea (creada:: …) (completada:: 2026-12-07T14:10:00-03:00[America/Santiago])
//! ```

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use jiff::ZonedDateTime;

use crate::model::Task;

const CREATED: &str = "creada";
const COMPLETED: &str = "completada";

/// Carpeta donde viven los archivos de tareas.
/// Prioridad: `TASKS_APP_DIR` > `$XDG_DATA_HOME/tasks_app` > `~/.local/share/tasks_app`.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("TASKS_APP_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("tasks_app");
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into());
    home.join(".local/share/tasks_app")
}

/// Lee un ajuste `clave=valor` de `ajustes.conf`.
pub fn read_setting(key: &str) -> Option<String> {
    let text = fs::read_to_string(data_dir().join("ajustes.conf")).ok()?;
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| v.trim().to_string())
    })
}

/// Escribe (o reemplaza) un ajuste en `ajustes.conf`.
pub fn write_setting(key: &str, value: &str) -> io::Result<()> {
    let path = data_dir().join("ajustes.conf");
    let old = fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = old
        .lines()
        .filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != key))
        .map(str::to_string)
        .collect();
    lines.push(format!("{key}={value}"));
    fs::create_dir_all(data_dir())?;
    fs::write(path, lines.join("\n") + "\n")
}

/// Carga una lista. Si el archivo no existe devuelve una lista vacía.
pub fn load(path: &Path) -> io::Result<Vec<Task>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(parse(&text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// Guarda una lista de forma atómica (archivo temporal + rename).
pub fn save(path: &Path, title: &str, tasks: &[Task]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("md.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(serialize(title, tasks).as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// Añade tareas al final del archivo histórico, bajo un encabezado con la
/// fecha y hora (con zona horaria) en que se archivaron. Nunca borra nada.
pub fn append_archive(path: &Path, archived_at: &ZonedDateTime, tasks: &[Task]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let is_new = !path.exists();
    let mut out = String::new();
    if is_new {
        out.push_str("# Completadas\n");
    }
    out.push_str(&format!("\n## Archivadas el {archived_at}\n\n"));
    write_tasks(&mut out, tasks, 0);

    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(out.as_bytes())?;
    f.sync_all()
}

/// Convierte texto Markdown en tareas. Ignora las líneas que no son checklist.
pub fn parse(text: &str) -> Vec<Task> {
    let items: Vec<(usize, Task)> = text.lines().filter_map(parse_line).collect();
    let mut i = 0;
    build(&items, &mut i, 0)
}

/// Devuelve (nivel de indentación, tarea sin subtareas) si la línea es un ítem de checklist.
fn parse_line(line: &str) -> Option<(usize, Task)> {
    let trimmed = line.trim_start();
    let indent: usize = line[..line.len() - trimmed.len()]
        .chars()
        .map(|c| if c == '\t' { 2 } else { 1 })
        .sum();
    let rest = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))?;
    let (done, title) = if let Some(t) = rest.strip_prefix("[ ]") {
        (false, t)
    } else {
        let t = rest.strip_prefix("[x]").or_else(|| rest.strip_prefix("[X]"))?;
        (true, t)
    };

    let mut title = title.to_string();
    let created = take_field(&mut title, CREATED);
    let completed = take_field(&mut title, COMPLETED).filter(|_| done);
    let title = title.trim();
    if title.is_empty() {
        return None;
    }
    let task = Task {
        uid: crate::model::next_uid(),
        title: title.to_string(),
        done,
        created,
        completed,
        subtasks: Vec::new(),
    };
    Some((indent / 2, task))
}

/// Quita el campo `(clave:: valor)` del título y devuelve el valor como fecha.
fn take_field(title: &mut String, key: &str) -> Option<ZonedDateTime> {
    let pat = format!("({key}:: ");
    let start = title.find(&pat)?;
    let end = start + title[start..].find(')')?;
    let value = title[start + pat.len()..end].trim().parse().ok();
    title.replace_range(start..=end, "");
    value
}

fn build(items: &[(usize, Task)], i: &mut usize, level: usize) -> Vec<Task> {
    let mut out = Vec::new();
    while *i < items.len() {
        let (l, ref task) = items[*i];
        if l < level {
            break;
        }
        *i += 1;
        let mut task = task.clone();
        task.uid = crate::model::next_uid();
        if *i < items.len() && items[*i].0 > l {
            task.subtasks = build(items, i, l + 1);
        }
        out.push(task);
    }
    out
}

/// Convierte tareas en texto Markdown.
pub fn serialize(title: &str, tasks: &[Task]) -> String {
    let mut out = format!("# {title}\n\n");
    write_tasks(&mut out, tasks, 0);
    out
}

fn write_tasks(out: &mut String, tasks: &[Task], depth: usize) {
    for t in tasks {
        let mark = if t.done { 'x' } else { ' ' };
        // Un título no puede contener saltos de línea en una línea de Markdown.
        let title = t.title.replace(['\n', '\r'], " ");
        out.push_str(&format!("{}- [{mark}] {title}", "  ".repeat(depth)));
        if let Some(c) = &t.created {
            out.push_str(&format!(" ({CREATED}:: {c})"));
        }
        if let Some(c) = t.completed.as_ref().filter(|_| t.done) {
            out.push_str(&format!(" ({COMPLETED}:: {c})"));
        }
        out.push('\n');
        write_tasks(out, &t.subtasks, depth + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EJEMPLO: &str = "# Hoy\n\n\
        - [ ] Presentación de minería (creada:: 2026-12-07T09:00:00-03:00[America/Santiago])\n\
        \x20 - [ ] Hacer presentación\n\
        \x20 - [x] Buscar datos (completada:: 2026-12-07T10:30:00-03:00[America/Santiago])\n\
        - [ ] Tesis\n\
        - [x] Trabajo minería (creada:: 2026-12-06T18:00:00-03:00[America/Santiago]) \
        (completada:: 2026-12-07T11:15:42-03:00[America/Santiago])\n";

    #[test]
    fn parsea_tareas_subtareas_y_fechas() {
        let tasks = parse(EJEMPLO);
        assert_eq!(tasks.len(), 3);
        assert_eq!(tasks[0].title, "Presentación de minería");
        assert_eq!(tasks[0].subtasks.len(), 2);
        assert!(tasks[0].subtasks[1].done);
        assert!(tasks[2].done);

        let c = tasks[2].completed.as_ref().unwrap();
        assert_eq!(c.time_zone().iana_name(), Some("America/Santiago"));
        assert_eq!(c.strftime("%H:%M:%S %:z").to_string(), "11:15:42 -03:00");
        assert!(tasks[0].created.is_some());
        assert!(tasks[1].created.is_none());
    }

    #[test]
    fn ida_y_vuelta_es_identica() {
        let tasks = parse(EJEMPLO);
        assert_eq!(serialize("Hoy", &tasks), EJEMPLO);
    }

    #[test]
    fn ignora_lineas_que_no_son_tareas() {
        let tasks = parse("texto suelto\n- item normal\n- [ ] real\n- [ ]   \n");
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "real");
    }

    #[test]
    fn acepta_tabs_y_mayusculas() {
        let tasks = parse("* [X] padre\n\t- [ ] hijo\n");
        assert!(tasks[0].done);
        assert_eq!(tasks[0].subtasks[0].title, "hijo");
    }

    #[test]
    fn fecha_invalida_se_ignora_sin_romper_el_titulo() {
        let tasks = parse("- [ ] Tesis (creada:: ayer)\n");
        assert_eq!(tasks[0].title, "Tesis");
        assert!(tasks[0].created.is_none());
    }

    fn tmp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("tasks_app_test_{name}_{}", std::process::id()))
    }

    #[test]
    fn guardar_y_cargar_en_disco() {
        let dir = tmp_dir("save");
        let path = dir.join("hoy.md");
        let tasks = parse(EJEMPLO);
        save(&path, "Hoy", &tasks).unwrap();
        assert_eq!(load(&path).unwrap(), tasks);
        assert!(load(&dir.join("no_existe.md")).unwrap().is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn archivar_agrega_sin_borrar_lo_anterior() {
        let dir = tmp_dir("archive");
        let path = dir.join("completadas.md");
        let done: Vec<Task> = parse(EJEMPLO).into_iter().filter(|t| t.done).collect();
        let t1: ZonedDateTime = "2026-12-07T12:00:00-03:00[America/Santiago]".parse().unwrap();
        let t2: ZonedDateTime = "2026-12-08T12:00:00-03:00[America/Santiago]".parse().unwrap();

        append_archive(&path, &t1, &done).unwrap();
        append_archive(&path, &t2, &done).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("# Completadas").count(), 1);
        assert!(text.contains("## Archivadas el 2026-12-07T12:00:00-03:00[America/Santiago]"));
        assert!(text.contains("## Archivadas el 2026-12-08T12:00:00-03:00[America/Santiago]"));
        assert_eq!(load(&path).unwrap().len(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }
}
