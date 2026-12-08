use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{
    self, Align, Align2, FontId, Frame, Id, Key, Layout, Margin, Rect, RichText, Sense, Stroke, Ui,
    vec2,
};
use jiff::ZonedDateTime;

use crate::model::{self, Task};
use crate::sound::Sound;
use crate::storage;
use crate::theme::{self, Palette, mix};
use crate::widgets::{self, Icon};

const LIST_TITLE: &str = "Hoy";
const LIST_FILE: &str = "hoy.md";
const ARCHIVE_FILE: &str = "completadas.md";
const MAX_WIDTH: f32 = 760.0;

/// Segundos que una tarea recién completada se queda en su sitio (para ver la
/// animación del check) antes de pasar a «Completadas».
const COMPLETE_DELAY: f64 = 0.65;
/// Duración del fundido de entrada de una tarea.
const APPEAR: f64 = 0.3;

/// Cambios pedidos durante el dibujado; se aplican al final del frame.
enum Action {
    Add(String),
    Toggle(usize),
    ToggleSub(usize, usize),
    Delete(usize),
    DeleteSub(usize, usize),
    StartSub(usize),
    AddSub(usize, String),
    CancelSub,
    StartEdit(Target),
    CommitEdit(Target, String),
    CancelEdit(Target),
    /// Mueve las tareas hechas a `completadas.md`.
    ArchiveDone,
}

/// Qué tarea se está editando: una principal o una subtarea.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Task(usize),
    Sub(usize, usize),
}

/// Edición en línea del título de una tarea.
struct EditState {
    target: Target,
    text: String,
    focus: bool,
}

/// Campo de texto abierto para añadir una subtarea a `parent`.
struct SubInput {
    parent: usize,
    text: String,
    focus: bool,
}

pub struct TasksApp {
    tasks: Vec<Task>,
    file: PathBuf,
    archive: PathBuf,
    new_task: String,
    /// Campo de nueva tarea visible (se abre con el botón + o la tecla A).
    adding: bool,
    focus_new: bool,
    sub_input: Option<SubInput>,
    editing: Option<EditState>,
    error: Option<String>,
    sound: Sound,
    /// Tema claro (si no, oscuro). Se guarda en `ajustes.conf`.
    light: bool,
    /// Último valor de la animación de tema aplicado a los widgets de egui.
    visuals_t: Option<f32>,
    show_done: bool,
    /// uid → instante en que apareció (para el fundido de entrada).
    born: HashMap<u64, f64>,
    /// uid → instante en que se completó (para retrasar su paso a «Completadas»).
    completing: HashMap<u64, f64>,
    /// Desarrollo: `TASKS_APP_SCREENSHOT=ruta.ppm` guarda una captura y cierra la app.
    screenshot: Option<PathBuf>,
}

impl TasksApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(1.15);

        let light = match storage::read_setting("tema").as_deref() {
            Some("claro") => true,
            Some("oscuro") => false,
            _ => cc.egui_ctx.system_theme() == Some(egui::Theme::Light),
        };

        let dir = storage::data_dir();
        let file = dir.join(LIST_FILE);
        let archive = dir.join(ARCHIVE_FILE);
        let (tasks, error) = match storage::load(&file) {
            Ok(t) => (t, None),
            Err(e) => (Vec::new(), Some(format!("No se pudo leer {}: {e}", file.display()))),
        };
        Self {
            tasks,
            file,
            archive,
            new_task: String::new(),
            adding: false,
            focus_new: false,
            sub_input: None,
            editing: None,
            error,
            sound: Sound::new(),
            light,
            visuals_t: None,
            show_done: true,
            born: HashMap::new(),
            completing: HashMap::new(),
            screenshot: std::env::var_os("TASKS_APP_SCREENSHOT").map(PathBuf::from),
        }
    }

    fn save(&mut self) {
        self.error = storage::save(&self.file, LIST_TITLE, &self.tasks)
            .err()
            .map(|e| format!("No se pudo guardar {}: {e}", self.file.display()));
    }

    fn toggle_theme(&mut self) {
        self.light = !self.light;
        let value = if self.light { "claro" } else { "oscuro" };
        if let Err(e) = storage::write_setting("tema", value) {
            self.error = Some(format!("No se pudo guardar el tema: {e}"));
        }
    }

    fn task_mut(&mut self, target: Target) -> Option<&mut Task> {
        match target {
            Target::Task(i) => self.tasks.get_mut(i),
            Target::Sub(i, j) => self.tasks.get_mut(i)?.subtasks.get_mut(j),
        }
    }

    fn open_new_task(&mut self) {
        self.adding = true;
        self.focus_new = true;
    }

    /// Una tarea recién completada sigue en «pendientes» unos instantes.
    fn is_settling(&self, task: &Task, time: f64) -> bool {
        task.done
            && self
                .completing
                .get(&task.uid)
                .is_some_and(|t| time - t < COMPLETE_DELAY)
    }

    /// Opacidad de entrada (0 → 1) de una tarea recién añadida o recién movida.
    fn appear_alpha(&self, task: &Task, time: f64) -> f32 {
        let start = if task.done {
            self.completing.get(&task.uid).map(|t| t + COMPLETE_DELAY)
        } else {
            self.born.get(&task.uid).copied()
        };
        start.map_or(1.0, |s| {
            egui::emath::easing::cubic_out(((time - s) / APPEAR).clamp(0.0, 1.0) as f32)
        })
    }

    fn apply(&mut self, actions: Vec<Action>, time: f64) {
        if actions.is_empty() {
            return;
        }
        let now = model::now();
        let mut changed = false;
        let mut archive_error = None;
        for action in actions {
            match action {
                Action::Add(title) => {
                    let task = Task::new(title, &now);
                    self.born.insert(task.uid, time);
                    self.tasks.push(task);
                    changed = true;
                }
                Action::Toggle(i) => {
                    let done = !self.tasks[i].done;
                    self.tasks[i].set_done(done, &now);
                    let uid = self.tasks[i].uid;
                    if done {
                        self.sound.ding();
                        self.completing.insert(uid, time);
                    } else {
                        self.completing.remove(&uid);
                        self.born.insert(uid, time);
                    }
                    changed = true;
                }
                Action::ToggleSub(i, j) => {
                    let sub = &mut self.tasks[i].subtasks[j];
                    let done = !sub.done;
                    sub.set_done(done, &now);
                    if done {
                        self.sound.ding();
                    }
                    changed = true;
                }
                Action::StartEdit(target) => {
                    if let Some(task) = self.task_mut(target) {
                        let text = task.title.clone();
                        self.editing = Some(EditState { target, text, focus: true });
                    }
                }
                Action::CommitEdit(target, title) => {
                    // Solo cerrar si sigue siendo la edición activa (puede haberse
                    // empezado otra en el mismo frame).
                    if self.editing.as_ref().is_some_and(|e| e.target == target) {
                        self.editing = None;
                    }
                    if let Some(task) = self.task_mut(target)
                        && !title.is_empty()
                        && task.title != title
                    {
                        task.title = title;
                        changed = true;
                    }
                }
                Action::CancelEdit(target) => {
                    if self.editing.as_ref().is_some_and(|e| e.target == target) {
                        self.editing = None;
                    }
                }
                Action::Delete(i) => {
                    self.editing = None;
                    self.tasks.remove(i);
                    match &mut self.sub_input {
                        Some(s) if s.parent == i => self.sub_input = None,
                        Some(s) if s.parent > i => s.parent -= 1,
                        _ => {}
                    }
                    changed = true;
                }
                Action::DeleteSub(i, j) => {
                    self.editing = None;
                    self.tasks[i].subtasks.remove(j);
                    changed = true;
                }
                Action::StartSub(i) => {
                    self.sub_input = Some(SubInput {
                        parent: i,
                        text: String::new(),
                        focus: true,
                    });
                }
                Action::AddSub(i, title) => {
                    self.tasks[i].subtasks.push(Task::new(title, &now));
                    // Una subtarea nueva pendiente reabre el padre si estaba hecho.
                    if self.tasks[i].done {
                        self.tasks[i].set_done(false, &now);
                        self.completing.remove(&self.tasks[i].uid);
                    }
                    changed = true;
                }
                Action::CancelSub => self.sub_input = None,
                Action::ArchiveDone => {
                    let done: Vec<Task> = self.tasks.iter().filter(|t| t.done).cloned().collect();
                    if done.is_empty() {
                        continue;
                    }
                    // Primero se escribe el histórico; solo si sale bien se quitan de la lista.
                    match storage::append_archive(&self.archive, &now, &done) {
                        Ok(()) => {
                            self.tasks.retain(|t| !t.done);
                            self.sub_input = None;
                            self.editing = None;
                            changed = true;
                        }
                        Err(e) => {
                            archive_error = Some(format!(
                                "No se pudo archivar en {}: {e}",
                                self.archive.display()
                            ));
                        }
                    }
                }
            }
        }
        if changed {
            self.save();
        }
        if archive_error.is_some() {
            self.error = archive_error;
        }
    }

    /// Limpia animaciones terminadas y dice si queda alguna en curso.
    fn tick_animations(&mut self, time: f64) -> bool {
        self.born.retain(|_, t| time - *t < APPEAR);
        self.completing.retain(|_, t| time - *t < COMPLETE_DELAY + APPEAR);
        !self.born.is_empty() || !self.completing.is_empty()
    }
}

impl eframe::App for TasksApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let time = ui.input(|i| i.time);

        // Tema: se anima el paso de oscuro a claro interpolando la paleta.
        let t = ctx.animate_bool_with_time(Id::unique("tema"), self.light, 0.35);
        let p = Palette::between(t);
        if self.visuals_t.is_none_or(|old| (old - t).abs() > 0.001) {
            theme::apply_visuals(&ctx, &p, t > 0.5);
            self.visuals_t = Some(t);
        }
        widgets::paint_background(ui.painter(), ui.max_rect(), &p);

        // Atajos globales (solo si no se está escribiendo).
        if !ctx.text_edit_focused() {
            let (a, t_key) = ui.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::NONE, Key::A),
                    i.consume_key(egui::Modifiers::NONE, Key::T),
                )
            });
            if a {
                self.open_new_task();
            }
            if t_key {
                self.toggle_theme();
            }
        }

        let mut actions = Vec::new();
        egui::CentralPanel::default()
            .frame(Frame::NONE.inner_margin(Margin { left: 22, right: 22, top: 28, bottom: 18 }))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    centered(ui, |ui| self.content(ui, &p, time, &mut actions));
                });
            });

        self.apply(actions, time);
        if self.tick_animations(time) {
            ctx.request_repaint();
        }
        self.maybe_screenshot(&ctx, time);
    }
}

impl TasksApp {
    /// Captura de pantalla para revisar el diseño sin interacción (solo desarrollo).
    fn maybe_screenshot(&mut self, ctx: &egui::Context, time: f64) {
        let Some(path) = &self.screenshot else { return };
        ctx.request_repaint();
        if time < 1.5 {
            return;
        }
        let path = path.clone();
        self.screenshot = None;
        let c = ctx.clone();
        ctx.request_screenshot(move |img| {
            let [w, h] = img.resolution();
            let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
            out.extend(img.pixels().iter().flat_map(|p| [p.r(), p.g(), p.b()]));
            if let Err(e) = std::fs::write(&path, out) {
                eprintln!("captura: {e}");
            }
            c.send_viewport_cmd(egui::ViewportCommand::Close);
        });
    }
}

impl TasksApp {
    fn content(&mut self, ui: &mut Ui, p: &Palette, time: f64, actions: &mut Vec<Action>) {
        // --- Cabecera: título, saludo y fecha, botones.
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(LIST_TITLE).family(theme::bold()).size(34.0).color(p.text));
                ui.label(RichText::new(subtitle(&model::now())).size(14.0).color(p.dim));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::fab(ui, "Añadir tarea (A)", p).clicked() {
                    self.open_new_task();
                }
                ui.add_space(10.0);
                let icon = if self.light { Icon::Moon } else { Icon::Sun };
                let tip = if self.light { "Tema oscuro (T)" } else { "Tema claro (T)" };
                if widgets::round_button(ui, icon, tip, p).clicked() {
                    self.toggle_theme();
                }
            });
        });

        // --- Progreso del día.
        let total = self.tasks.len();
        let done_n = self.tasks.iter().filter(|t| t.done).count();
        if total > 0 {
            ui.add_space(16.0);
            let target = done_n as f32 / total as f32;
            let frac = ui.ctx().animate_value_with_time(Id::unique("progreso"), target, 0.5);
            ui.horizontal(|ui| {
                let msg = if done_n == total { "¡Todo listo por hoy!" } else { "Progreso del día" };
                let color = if done_n == total { p.accent } else { p.dim };
                ui.label(RichText::new(msg).size(13.0).color(color));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{done_n} de {total}"))
                            .family(theme::semibold())
                            .size(13.0)
                            .color(p.accent),
                    );
                });
            });
            ui.add_space(2.0);
            widgets::progress_bar(ui, frac, p);
        }
        ui.add_space(18.0);

        // --- Campo de nueva tarea.
        let open = ui.ctx().animate_bool_with_time(Id::unique("nueva"), self.adding, 0.2);
        if self.adding || open > 0.0 {
            ui.scope(|ui| {
                ui.multiply_opacity(open);
                self.new_task_input(ui, p, actions);
            });
            ui.add_space(12.0 * open);
        }

        // --- Pendientes (incluye las recién completadas mientras se anima su check).
        let pending: Vec<usize> = (0..self.tasks.len())
            .filter(|&i| !self.tasks[i].done || self.is_settling(&self.tasks[i], time))
            .collect();
        if pending.is_empty() && !self.adding {
            empty_state(ui, p, total > 0);
        }
        for i in pending {
            let alpha = self.appear_alpha(&self.tasks[i], time);
            self.task_card(ui, i, p, alpha, actions);
            ui.add_space(8.0);
        }

        // --- Completadas.
        let done: Vec<usize> = (0..self.tasks.len())
            .filter(|&i| self.tasks[i].done && !self.is_settling(&self.tasks[i], time))
            .collect();
        if !done.is_empty() {
            ui.add_space(14.0);
            if section_header(ui, "Completadas", done.len(), self.show_done, p).clicked() {
                self.show_done = !self.show_done;
            }
            let o = ui.ctx().animate_bool_with_time(Id::unique("ver_hechas"), self.show_done, 0.22);
            if o > 0.0 {
                ui.add_space(8.0 * o);
                ui.scope(|ui| {
                    ui.multiply_opacity(o);
                    for i in done {
                        let alpha = self.appear_alpha(&self.tasks[i], time);
                        self.task_card(ui, i, p, alpha, actions);
                        ui.add_space(8.0);
                    }
                    ui.add_space(8.0);
                    ui.vertical_centered(|ui| {
                        let btn = widgets::pill_button(ui, "Mover completadas al archivo", p)
                            .on_hover_text(format!(
                                "Se guardan con fecha, hora y zona horaria en {}",
                                self.archive.display()
                            ));
                        if btn.clicked() {
                            actions.push(Action::ArchiveDone);
                        }
                    });
                });
            }
        }

        // --- Pie.
        ui.add_space(28.0);
        if let Some(err) = &self.error {
            ui.label(RichText::new(err).color(p.danger));
        }
        for (label, path) in [("Lista", &self.file), ("Archivo", &self.archive)] {
            ui.label(
                RichText::new(format!("{label}: {}", path.display())).size(11.0).color(p.faint),
            );
        }
    }

    fn new_task_input(&mut self, ui: &mut Ui, p: &Palette, actions: &mut Vec<Action>) {
        let focused = ui.ctx().memory(|m| m.focused()) == Some(Id::unique("nueva_tarea_input"));
        Frame::new()
            .fill(p.input_bg)
            .corner_radius(14)
            .inner_margin(Margin::symmetric(16, 12))
            .stroke(Stroke::new(1.5, if focused { p.accent } else { p.faint.gamma_multiply(0.4) }))
            .shadow(p.card_shadow(0.5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                    widgets::paint_icon(ui.painter(), Icon::Plus, r.center(), 14.0, p.accent);
                    ui.add_space(4.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.new_task)
                            .id(Id::unique("nueva_tarea_input"))
                            .frame(Frame::NONE)
                            .hint_text(
                                RichText::new("Nueva tarea… (Enter para añadir, Esc para cerrar)")
                                    .color(p.dim),
                            )
                            .font(FontId::proportional(16.0))
                            .text_color(p.text)
                            .desired_width(f32::INFINITY),
                    );
                    if self.focus_new {
                        resp.request_focus();
                        self.focus_new = false;
                    }
                    if resp.lost_focus() {
                        let enter = ui.input(|i| i.key_pressed(Key::Enter));
                        let title = self.new_task.trim().to_string();
                        if enter && !title.is_empty() {
                            actions.push(Action::Add(title));
                            self.new_task.clear();
                            self.focus_new = true; // seguir añadiendo
                        } else {
                            self.adding = false;
                            self.new_task.clear();
                        }
                    }
                });
            });
    }

    fn task_card(&mut self, ui: &mut Ui, i: usize, p: &Palette, alpha: f32, actions: &mut Vec<Action>) {
        let task = &self.tasks[i];
        let id = Id::unique(("tarjeta", task.uid));
        let hovered = was_hovered(ui, id);
        let h = ui.ctx().animate_bool_with_time(id.with("hover"), hovered, 0.15);
        let busy = self
            .editing
            .as_ref()
            .is_some_and(|e| matches!(e.target, Target::Task(x) if x == i))
            || self.sub_input.as_ref().is_some_and(|s| s.parent == i);
        let icons = if busy { 1.0 } else { h };

        let resp = ui
            .scope(|ui| {
                ui.multiply_opacity(alpha);
                // Entrada: se desliza un poco hacia arriba mientras aparece.
                ui.add_space((1.0 - alpha) * 10.0);
                Frame::new()
                    .fill(mix(p.card, p.card_hover, h))
                    .corner_radius(14)
                    .inner_margin(Margin::symmetric(14, 10))
                    .shadow(p.card_shadow(h))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        let target = Target::Task(i);
                        let edit = self.editing.as_mut().filter(|e| e.target == target);
                        let row = task_row(ui, task, id, p, true, 16.0, edit, icons);
                        if row.toggled {
                            actions.push(Action::Toggle(i));
                        }
                        if row.delete {
                            actions.push(Action::Delete(i));
                        }
                        if row.add_sub {
                            actions.push(Action::StartSub(i));
                        }
                        row.push_edit_actions(target, actions);

                        for (j, sub) in task.subtasks.iter().enumerate() {
                            ui.add_space(6.0);
                            let sid = Id::unique(("subtarea", sub.uid));
                            let sh = ui.ctx().animate_bool_with_time(
                                sid.with("hover"),
                                was_hovered(ui, sid),
                                0.15,
                            );
                            let target = Target::Sub(i, j);
                            let sub_busy = self.editing.as_ref().is_some_and(|e| e.target == target);
                            let r = Frame::new()
                                .fill(mix(p.sub_card, p.card_hover, sh * 0.5))
                                .corner_radius(10)
                                .inner_margin(Margin::symmetric(10, 6))
                                .outer_margin(Margin { left: 34, ..Default::default() })
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    let edit = self.editing.as_mut().filter(|e| e.target == target);
                                    let icons = if sub_busy { 1.0 } else { sh };
                                    let row = task_row(ui, sub, sid, p, false, 14.5, edit, icons);
                                    if row.toggled {
                                        actions.push(Action::ToggleSub(i, j));
                                    }
                                    if row.delete {
                                        actions.push(Action::DeleteSub(i, j));
                                    }
                                    row.push_edit_actions(target, actions);
                                })
                                .response;
                            remember_rect(ui, sid, r.rect);
                        }

                        if let Some(input) = self.sub_input.as_mut().filter(|s| s.parent == i) {
                            ui.add_space(6.0);
                            sub_task_input(ui, input, p, i, actions);
                        }
                    })
                    .response
            })
            .inner;
        remember_rect(ui, id, resp.rect);
    }
}

fn sub_task_input(ui: &mut Ui, input: &mut SubInput, p: &Palette, i: usize, actions: &mut Vec<Action>) {
    Frame::new()
        .fill(p.input_bg)
        .corner_radius(10)
        .inner_margin(Margin::symmetric(10, 6))
        .outer_margin(Margin { left: 34, ..Default::default() })
        .stroke(Stroke::new(1.2, p.accent.gamma_multiply(0.7)))
        .show(ui, |ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut input.text)
                    .frame(Frame::NONE)
                    .hint_text(
                        RichText::new("Subtarea… (Enter para añadir, Esc para cerrar)").color(p.dim),
                    )
                    .text_color(p.text)
                    .desired_width(f32::INFINITY),
            );
            if input.focus {
                resp.request_focus();
                input.focus = false;
            }
            if resp.lost_focus() {
                let enter = ui.input(|i| i.key_pressed(Key::Enter));
                let title = input.text.trim().to_string();
                if enter && !title.is_empty() {
                    actions.push(Action::AddSub(i, title));
                    input.text.clear();
                    input.focus = true; // seguir añadiendo
                } else {
                    actions.push(Action::CancelSub);
                }
            }
        });
}

/// ¿Estaba el mouse sobre este elemento en el frame anterior?
fn was_hovered(ui: &Ui, id: Id) -> bool {
    ui.data(|d| d.get_temp::<Rect>(id)).is_some_and(|r| ui.rect_contains_pointer(r))
}

fn remember_rect(ui: &Ui, id: Id, rect: Rect) {
    ui.data_mut(|d| d.insert_temp(id, rect));
}

#[derive(Default)]
struct RowResponse {
    toggled: bool,
    delete: bool,
    add_sub: bool,
    start_edit: bool,
    commit_edit: Option<String>,
    cancel_edit: bool,
}

impl RowResponse {
    fn push_edit_actions(self, target: Target, actions: &mut Vec<Action>) {
        if self.start_edit {
            actions.push(Action::StartEdit(target));
        }
        if let Some(title) = self.commit_edit {
            actions.push(Action::CommitEdit(target, title));
        }
        if self.cancel_edit {
            actions.push(Action::CancelEdit(target));
        }
    }
}

/// Fila con checkbox, título y botones (que aparecen al pasar el mouse).
/// Al pasar el mouse por el título se ven las fechas. Con `edit` el título
/// se muestra como campo de texto editable.
#[allow(clippy::too_many_arguments)]
fn task_row(
    ui: &mut Ui,
    task: &Task,
    id: Id,
    p: &Palette,
    can_add_sub: bool,
    size: f32,
    edit: Option<&mut EditState>,
    icons: f32,
) -> RowResponse {
    let mut out = RowResponse::default();
    let editing = edit.is_some();
    ui.horizontal(|ui| {
        if widgets::check_circle(ui, id, task.done, p).clicked() {
            out.toggled = true;
        }
        ui.add_space(4.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_button(ui, Icon::Close, "Borrar", icons, p, true).clicked() {
                out.delete = true;
            }
            if can_add_sub
                && widgets::icon_button(ui, Icon::Plus, "Añadir subtarea", icons, p, false).clicked()
            {
                out.add_sub = true;
            }
            if !editing
                && widgets::icon_button(ui, Icon::Pencil, "Editar (o doble clic en el título)", icons, p, false)
                    .clicked()
            {
                out.start_edit = true;
            }
            // Hora de completado (solo en tareas principales; en subtareas va en el tooltip).
            if let Some(c) = task.completed.as_ref().filter(|_| task.done && can_add_sub) {
                ui.label(RichText::new(c.strftime("%H:%M").to_string()).size(12.0).color(p.dim));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if let Some(edit) = edit {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut edit.text)
                            .font(FontId::proportional(size))
                            .text_color(p.text)
                            .desired_width(f32::INFINITY),
                    );
                    if edit.focus {
                        resp.request_focus();
                        edit.focus = false;
                    }
                    // Enter o clic fuera guardan; Esc cancela.
                    if resp.lost_focus() {
                        if ui.input(|i| i.key_pressed(Key::Escape)) {
                            out.cancel_edit = true;
                        } else {
                            out.commit_edit = Some(edit.text.trim().to_string());
                        }
                    }
                    return;
                }

                // El color del título acompaña la animación del check.
                let t = ui.ctx().animate_bool_with_time(id.with("chk"), task.done, 0.28);
                let mut text = RichText::new(&task.title).size(size).color(mix(p.text, p.dim, t));
                if task.done {
                    text = text.strikethrough();
                }
                let label = ui.add(egui::Label::new(text).wrap().sense(Sense::click()));
                if label.double_clicked() {
                    out.start_edit = true;
                }
                if let Some(info) = dates_tooltip(task) {
                    label.on_hover_text(info);
                }
            });
        });
    });
    out
}

/// Encabezado plegable «Completadas · n» con flecha animada.
fn section_header(ui: &mut Ui, title: &str, count: usize, open: bool, p: &Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let ctx = ui.ctx();
    let o = ctx.animate_bool_with_time(resp.id.with("abierto"), open, 0.2);
    let h = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    let painter = ui.painter();
    let color = mix(p.dim, p.text, h);
    let c = rect.left_center() + vec2(9.0, 0.0);
    widgets::paint_icon(painter, Icon::Chevron { open: o }, c, 12.0, color);
    let text_pos = rect.left_center() + vec2(24.0, 0.0);
    let galley = painter.layout_no_wrap(title.to_string(), FontId::new(16.0, theme::semibold()), color);
    let w = galley.size().x;
    painter.galley(text_pos - vec2(0.0, galley.size().y / 2.0), galley, color);
    // Contador en una pastilla.
    let badge = Rect::from_center_size(text_pos + vec2(w + 20.0, 0.0), vec2(26.0, 18.0));
    painter.rect_filled(badge, 9.0, p.accent.gamma_multiply(0.2));
    painter.text(
        badge.center(),
        Align2::CENTER_CENTER,
        count.to_string(),
        FontId::new(12.0, theme::semibold()),
        p.accent,
    );
    resp
}

fn empty_state(ui: &mut Ui, p: &Palette, all_done: bool) {
    Frame::new()
        .fill(p.card.gamma_multiply(0.55))
        .corner_radius(14)
        .inner_margin(Margin::symmetric(18, 22))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                let (title, hint) = if all_done {
                    ("Nada pendiente", "Buen trabajo. Puedes mover las completadas al archivo.")
                } else {
                    ("Aún no hay tareas", "Pulsa A o el botón + para añadir la primera.")
                };
                ui.label(RichText::new(title).family(theme::semibold()).size(17.0).color(p.text));
                ui.add_space(4.0);
                ui.label(RichText::new(hint).size(13.0).color(p.dim));
            });
        });
}

/// «Buenas tardes · martes 8 de diciembre»
fn subtitle(now: &ZonedDateTime) -> String {
    use jiff::civil::Weekday::*;
    const MESES: [&str; 12] = [
        "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre",
        "octubre", "noviembre", "diciembre",
    ];
    let dia = match now.weekday() {
        Monday => "lunes",
        Tuesday => "martes",
        Wednesday => "miércoles",
        Thursday => "jueves",
        Friday => "viernes",
        Saturday => "sábado",
        Sunday => "domingo",
    };
    let saludo = match now.hour() {
        5..=11 => "Buenos días",
        12..=19 => "Buenas tardes",
        _ => "Buenas noches",
    };
    let mes = MESES[(now.month() as usize).clamp(1, 12) - 1];
    format!("{saludo} · {dia} {} de {mes}", now.day())
}

/// «Creada: 07-12-2026 12:46 (America/Santiago, -03:00)» y lo mismo para completada.
fn dates_tooltip(task: &Task) -> Option<String> {
    const FMT: &str = "%d-%m-%Y %H:%M (%Q, %:z)";
    let mut lines = Vec::new();
    if let Some(c) = &task.created {
        lines.push(format!("Creada: {}", c.strftime(FMT)));
    }
    if let Some(c) = task.completed.as_ref().filter(|_| task.done) {
        lines.push(format!("Completada: {}", c.strftime(FMT)));
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Dibuja el contenido centrado con un ancho máximo.
fn centered(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let avail = ui.available_width();
    let width = avail.min(MAX_WIDTH);
    ui.horizontal_top(|ui| {
        ui.add_space((avail - width) / 2.0);
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui);
        });
    });
}
