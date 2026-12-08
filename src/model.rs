use std::sync::atomic::{AtomicU64, Ordering};

use jiff::{Unit, ZonedDateTime};

/// Identificador interno (solo en memoria) para animaciones y estado de la UI.
pub fn next_uid() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Fecha y hora actual con la zona horaria del sistema, redondeada al segundo.
pub fn now() -> ZonedDateTime {
    let z = ZonedDateTime::now();
    z.round(Unit::Second).unwrap_or(z)
}

/// Una tarea con sus subtareas.
#[derive(Debug, Clone)]
pub struct Task {
    /// No se guarda en disco; solo identifica la tarea mientras la app está abierta.
    pub uid: u64,
    pub title: String,
    pub done: bool,
    /// Cuándo se creó (con zona horaria). `None` en tareas antiguas o escritas a mano.
    pub created: Option<ZonedDateTime>,
    /// Cuándo se completó (con zona horaria). Solo si `done`.
    pub completed: Option<ZonedDateTime>,
    pub subtasks: Vec<Task>,
}

/// Dos tareas son iguales si coincide su contenido (el `uid` no cuenta).
impl PartialEq for Task {
    fn eq(&self, o: &Self) -> bool {
        self.title == o.title
            && self.done == o.done
            && self.created == o.created
            && self.completed == o.completed
            && self.subtasks == o.subtasks
    }
}

impl Eq for Task {}

impl Task {
    pub fn new(title: impl Into<String>, now: &ZonedDateTime) -> Self {
        Self {
            uid: next_uid(),
            title: title.into(),
            done: false,
            created: Some(now.clone()),
            completed: None,
            subtasks: Vec::new(),
        }
    }

    /// Marca la tarea como hecha o pendiente. Completar una tarea completa
    /// también todas sus subtareas; desmarcarla no toca las subtareas.
    /// Las subtareas que ya estaban hechas conservan su hora de completado.
    pub fn set_done(&mut self, done: bool, now: &ZonedDateTime) {
        if done {
            if !self.done {
                self.completed = Some(now.clone());
            }
            self.done = true;
            for sub in &mut self.subtasks {
                sub.set_done(true, now);
            }
        } else {
            self.done = false;
            self.completed = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completar_padre_completa_hijos() {
        let t0 = now();
        let mut t = Task::new("padre", &t0);
        t.subtasks.push(Task::new("hijo", &t0));
        t.set_done(true, &t0);
        assert!(t.subtasks[0].done);
        assert_eq!(t.completed, Some(t0.clone()));
        assert_eq!(t.subtasks[0].completed, Some(t0.clone()));

        t.set_done(false, &t0);
        assert!(!t.done);
        assert_eq!(t.completed, None);
        assert!(t.subtasks[0].done, "desmarcar el padre no desmarca los hijos");
    }

    #[test]
    fn subtarea_ya_hecha_conserva_su_hora() {
        let antes: ZonedDateTime = "2026-12-01T10:00:00-03:00[America/Santiago]".parse().unwrap();
        let despues = now();
        let mut t = Task::new("padre", &antes);
        let mut hijo = Task::new("hijo", &antes);
        hijo.set_done(true, &antes);
        t.subtasks.push(hijo);
        t.set_done(true, &despues);
        assert_eq!(t.subtasks[0].completed, Some(antes));
        assert_eq!(t.completed, Some(despues));
    }
}
