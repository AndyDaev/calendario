//! Interfaz: barra superior, mini-mes, rejilla semanal/diaria y panel de edición.

use crate::model::{Event, Store};
use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Key, Pos2, Rect, ScrollArea,
    Sense, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2,
};

const HOUR_H: f32 = 48.0;
const GUTTER: f32 = 62.0;
const HEADER_H: f32 = 46.0;
const SNAP_MIN: i64 = 15;

const DAYS_SHORT: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
const DAYS_LETTER: [&str; 7] = ["L", "M", "X", "J", "V", "S", "D"];
const MONTHS: [&str; 12] = [
    "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre",
    "octubre", "noviembre", "diciembre",
];

pub const PALETTE: [(&str, Color32); 8] = [
    ("Azul", Color32::from_rgb(66, 133, 244)),
    ("Verde", Color32::from_rgb(52, 168, 83)),
    ("Rojo", Color32::from_rgb(234, 67, 53)),
    ("Amarillo", Color32::from_rgb(244, 180, 0)),
    ("Morado", Color32::from_rgb(142, 99, 206)),
    ("Naranja", Color32::from_rgb(255, 128, 50)),
    ("Turquesa", Color32::from_rgb(0, 172, 193)),
    ("Gris", Color32::from_rgb(128, 134, 139)),
];

#[derive(PartialEq, Clone, Copy)]
enum View {
    Day,
    Week,
}

enum Drag {
    Create { day: NaiveDate, a: i64, b: i64 },
    Move { id: u64, offset: TimeDelta },
    Resize { id: u64 },
}

/// Rectángulo de un evento en pantalla (un evento que cruza la medianoche tiene varios).
struct EvBox {
    id: u64,
    rect: Rect,
    is_end: bool,
}

pub struct CalendarApp {
    store: Store,
    anchor: NaiveDate,
    mini_month: NaiveDate,
    view: View,
    selected: Option<u64>,
    drag: Option<Drag>,
    focus_title: bool,
    scrolled_initial: bool,
    // Búferes de texto del editor
    buf_date: String,
    buf_date_end: String,
    buf_start: String,
    buf_end: String,
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

fn midnight(d: NaiveDate) -> NaiveDateTime {
    d.and_hms_opt(0, 0, 0).unwrap()
}

fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap()
}

fn week_start(d: NaiveDate) -> NaiveDate {
    d - TimeDelta::days(d.weekday().num_days_from_monday() as i64)
}

fn add_months(d: NaiveDate, n: i32) -> NaiveDate {
    let m0 = d.year() * 12 + d.month0() as i32 + n;
    NaiveDate::from_ymd_opt(m0.div_euclid(12), m0.rem_euclid(12) as u32 + 1, 1).unwrap()
}

fn mins_of(dt: NaiveDateTime, day: NaiveDate) -> i64 {
    (dt - midnight(day)).num_minutes()
}

fn parse_time(s: &str) -> Option<NaiveTime> {
    let s = s.trim().replace('.', ":").replace('h', ":");
    let (h, m) = match s.split_once(':') {
        Some((h, m)) => (h.parse().ok()?, if m.is_empty() { 0 } else { m.parse().ok()? }),
        None if s.len() <= 2 => (s.parse().ok()?, 0),
        None if s.len() == 4 => (s[..2].parse().ok()?, s[2..].parse().ok()?),
        None => return None,
    };
    NaiveTime::from_hms_opt(h, m, 0)
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%d/%m/%Y").ok()
}

fn month_title(d: NaiveDate) -> String {
    let m = MONTHS[d.month0() as usize];
    let mut c = m.chars();
    let m = c.next().unwrap().to_uppercase().collect::<String>() + c.as_str();
    format!("{m} {}", d.year())
}

fn event_color(ev: &Event) -> Color32 {
    PALETTE[ev.color % PALETTE.len()].1
}

/// Campo de texto con búfer que solo aplica el valor al perder el foco / pulsar Enter.
fn buffered_field(ui: &mut Ui, id: &str, buf: &mut String, current: String, width: f32) -> Option<String> {
    let r = ui.add(TextEdit::singleline(buf).id(Id::unique(id)).desired_width(width));
    if r.lost_focus() {
        let v = buf.clone();
        *buf = current;
        Some(v)
    } else {
        if !r.has_focus() {
            *buf = current;
        }
        None
    }
}

impl CalendarApp {
    pub fn new(_cc: &eframe::CreationContext<'_>, store: Store) -> Self {
        let t = today();
        Self {
            store,
            anchor: t,
            mini_month: first_of_month(t),
            view: View::Week,
            selected: None,
            drag: None,
            focus_title: false,
            scrolled_initial: false,
            buf_date: String::new(),
            buf_date_end: String::new(),
            buf_start: String::new(),
            buf_end: String::new(),
        }
    }

    fn visible_days(&self) -> Vec<NaiveDate> {
        match self.view {
            View::Day => vec![self.anchor],
            View::Week => {
                let s = week_start(self.anchor);
                (0..7).map(|i| s + TimeDelta::days(i)).collect()
            }
        }
    }

    fn go(&mut self, dir: i64) {
        let step = if self.view == View::Week { 7 } else { 1 };
        self.anchor += TimeDelta::days(step * dir);
        self.mini_month = first_of_month(self.anchor);
    }

    fn go_to(&mut self, d: NaiveDate) {
        self.anchor = d;
        self.mini_month = first_of_month(d);
    }

    fn new_event(&mut self, start: NaiveDateTime, end: NaiveDateTime, all_day: bool) {
        let id = self.store.add(Event {
            id: 0,
            title: String::new(),
            start,
            end,
            all_day,
            color: 0,
            notes: String::new(),
            uid: None,
        });
        self.selected = Some(id);
        self.focus_title = true;
    }

    fn delete_selected(&mut self) {
        if let Some(id) = self.selected.take() {
            self.store.remove(id);
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                ctx.memory_mut(|m| m.stop_text_input());
            }
            return;
        }
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if pressed(Key::T) {
            self.go_to(today());
        }
        if pressed(Key::ArrowLeft) || pressed(Key::J) {
            self.go(-1);
        }
        if pressed(Key::ArrowRight) || pressed(Key::K) {
            self.go(1);
        }
        if pressed(Key::D) {
            self.view = View::Day;
        }
        if pressed(Key::W) || pressed(Key::S) {
            self.view = View::Week;
        }
        if pressed(Key::Escape) {
            self.selected = None;
        }
        if pressed(Key::Delete) || pressed(Key::Backspace) {
            self.delete_selected();
        }
        if pressed(Key::N) || pressed(Key::C) {
            let start = if self.anchor == today() {
                let n = now();
                midnight(n.date()) + TimeDelta::hours(n.hour() as i64 + 1)
            } else {
                midnight(self.anchor) + TimeDelta::hours(9)
            };
            self.new_event(start, start + TimeDelta::hours(1), false);
        }
    }

    // ───────────────────────── Barra superior ─────────────────────────

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            if ui.button("Hoy").on_hover_text("T").clicked() {
                self.go_to(today());
            }
            if ui.button("‹").on_hover_text("← / J").clicked() {
                self.go(-1);
            }
            if ui.button("›").on_hover_text("→ / K").clicked() {
                self.go(1);
            }
            let title = match self.view {
                View::Week => {
                    let s = week_start(self.anchor);
                    let e = s + TimeDelta::days(6);
                    if s.month() == e.month() {
                        month_title(s)
                    } else {
                        format!("{} – {}", month_title(s), month_title(e))
                    }
                }
                View::Day => format!(
                    "{} {} de {}",
                    DAYS_SHORT[self.anchor.weekday().num_days_from_monday() as usize],
                    self.anchor.day(),
                    month_title(self.anchor)
                ),
            };
            ui.label(egui::RichText::new(title).size(18.0).strong());

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                ui.weak("Atajos").on_hover_text(
                    "Atajos\n\
                     T  ir a hoy\n\
                     ← → / J K  anterior / siguiente\n\
                     D  vista día · W  vista semana\n\
                     N / C  nuevo evento\n\
                     Supr  borrar evento · Esc  deseleccionar\n\n\
                     Arrastra en un hueco para crear.\n\
                     Arrastra un evento para moverlo,\n\
                     o su borde inferior para cambiar la duración.",
                );
                ui.selectable_value(&mut self.view, View::Week, "Semana");
                ui.selectable_value(&mut self.view, View::Day, "Día");
            });
        });
    }

    // ───────────────────────── Panel izquierdo ─────────────────────────

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(month_title(self.mini_month)).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("›").clicked() {
                    self.mini_month = add_months(self.mini_month, 1);
                }
                if ui.small_button("‹").clicked() {
                    self.mini_month = add_months(self.mini_month, -1);
                }
            });
        });
        ui.add_space(4.0);
        self.mini_calendar(ui);

        ui.add_space(14.0);
        ui.separator();
        ui.label(egui::RichText::new("Próximos").strong());
        ui.add_space(4.0);

        let n = now();
        let mut upcoming: Vec<&Event> = self
            .store
            .events
            .iter()
            .filter(|e| if e.all_day { e.end.date() >= n.date() } else { e.end > n })
            .collect();
        upcoming.sort_by_key(|e| e.start);
        let mut clicked = None;
        let mut last_day = None;
        if upcoming.is_empty() {
            ui.weak("Sin eventos próximos");
        }
        for ev in upcoming.into_iter().take(10) {
            let day = ev.start.date().max(n.date());
            if last_day != Some(day) {
                last_day = Some(day);
                let label = if day == n.date() {
                    "Hoy".to_string()
                } else if day == n.date() + TimeDelta::days(1) {
                    "Mañana".to_string()
                } else {
                    format!(
                        "{} {} {}",
                        DAYS_SHORT[day.weekday().num_days_from_monday() as usize],
                        day.day(),
                        &MONTHS[day.month0() as usize][..3]
                    )
                };
                ui.add_space(4.0);
                ui.weak(label);
            }
            let when = if ev.all_day { "Todo el día".to_string() } else { ev.start.format("%H:%M").to_string() };
            let title = if ev.title.is_empty() { "(Sin título)" } else { &ev.title };
            let resp = ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(4.0, 16.0), Sense::hover());
                ui.painter().rect_filled(r, 2.0, event_color(ev));
                ui.selectable_label(self.selected == Some(ev.id), format!("{when}  {title}"))
            });
            if resp.inner.clicked() {
                clicked = Some((ev.id, ev.start.date()));
            }
        }
        if let Some((id, d)) = clicked {
            self.selected = Some(id);
            self.go_to(d);
        }
    }

    fn mini_calendar(&mut self, ui: &mut Ui) {
        let cell = vec2(28.0, 24.0);
        let first = self.mini_month;
        let grid_start = week_start(first);
        let t = today();
        let visible = self.visible_days();
        let (v0, v1) = (visible[0], *visible.last().unwrap());

        let (rect, _) = ui.allocate_exact_size(vec2(cell.x * 7.0, cell.y * 7.0), Sense::hover());
        let painter = ui.painter_at(rect);
        let vis = ui.visuals().clone();
        for (i, l) in DAYS_LETTER.iter().enumerate() {
            let c = rect.min + vec2(cell.x * (i as f32 + 0.5), cell.y * 0.5);
            painter.text(c, Align2::CENTER_CENTER, *l, FontId::proportional(11.0), vis.weak_text_color());
        }
        for i in 0..42 {
            let d = grid_start + TimeDelta::days(i);
            let (row, col) = (i / 7 + 1, i % 7);
            let r = Rect::from_min_size(rect.min + vec2(cell.x * col as f32, cell.y * row as f32), cell);
            let resp = ui.interact(r, Id::unique(("mini", d)), Sense::click());
            if d >= v0 && d <= v1 {
                painter.rect_filled(r.shrink(1.0), 4.0, vis.selection.bg_fill.gamma_multiply(0.35));
            }
            if resp.hovered() {
                painter.rect_filled(r.shrink(1.0), 4.0, vis.widgets.hovered.weak_bg_fill);
            }
            let mut color = if d.month() == first.month() { vis.text_color() } else { vis.weak_text_color() };
            if d == t {
                painter.circle_filled(r.center(), 10.0, PALETTE[2].1);
                color = Color32::WHITE;
            }
            painter.text(r.center(), Align2::CENTER_CENTER, d.day().to_string(), FontId::proportional(12.0), color);
            if d != t && self.store.events.iter().any(|e| e.touches(d)) {
                painter.circle_filled(r.center_bottom() - vec2(0.0, 3.0), 1.5, vis.weak_text_color());
            }
            if resp.clicked() {
                self.anchor = d;
            }
        }
    }

    // ───────────────────────── Panel de edición ─────────────────────────

    fn editor(&mut self, ui: &mut Ui) {
        let Some(id) = self.selected else { return };
        let Some(idx) = self.store.index_of(id) else {
            self.selected = None;
            return;
        };
        let mut changed = false;
        let mut delete = false;
        let ev = &mut self.store.events[idx];

        ui.add_space(8.0);
        let title = ui.add(
            TextEdit::singleline(&mut ev.title)
                .hint_text("Añadir título")
                .font(egui::TextStyle::Heading)
                .desired_width(f32::INFINITY),
        );
        if self.focus_title {
            title.request_focus();
            self.focus_title = false;
        }
        changed |= title.changed();
        ui.add_space(8.0);

        let was_all_day = ev.all_day;
        changed |= ui.checkbox(&mut ev.all_day, "Todo el día").changed();
        if ev.all_day != was_all_day {
            let d = ev.start.date();
            if ev.all_day {
                ev.start = midnight(d);
                ev.end = midnight(ev.end.date().max(d));
            } else {
                ev.start = midnight(d) + TimeDelta::hours(9);
                ev.end = ev.start + TimeDelta::hours(1);
            }
        }
        ui.add_space(4.0);

        egui::Grid::new("ev_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            if ev.all_day {
                ui.label("Desde");
                let cur = ev.start.format("%d/%m/%Y").to_string();
                if let Some(s) = buffered_field(ui, "f_date", &mut self.buf_date, cur, 100.0)
                    && let Some(d) = parse_date(&s)
                {
                    let len = ev.end.date() - ev.start.date();
                    ev.start = midnight(d);
                    ev.end = midnight(d + len);
                    changed = true;
                }
                ui.end_row();
                ui.label("Hasta");
                let cur = ev.end.format("%d/%m/%Y").to_string();
                if let Some(s) = buffered_field(ui, "f_date_end", &mut self.buf_date_end, cur, 100.0)
                    && let Some(d) = parse_date(&s)
                {
                    ev.end = midnight(d.max(ev.start.date()));
                    changed = true;
                }
                ui.end_row();
            } else {
                ui.label("Fecha");
                let cur = ev.start.format("%d/%m/%Y").to_string();
                if let Some(s) = buffered_field(ui, "f_date", &mut self.buf_date, cur, 100.0)
                    && let Some(d) = parse_date(&s)
                {
                    let delta = d - ev.start.date();
                    ev.start += delta;
                    ev.end += delta;
                    changed = true;
                }
                ui.end_row();
                ui.label("Hora");
                ui.horizontal(|ui| {
                    let cur = ev.start.format("%H:%M").to_string();
                    if let Some(s) = buffered_field(ui, "f_start", &mut self.buf_start, cur, 48.0)
                        && let Some(t) = parse_time(&s)
                    {
                        let dur = ev.duration();
                        ev.start = ev.start.date().and_time(t);
                        ev.end = ev.start + dur;
                        changed = true;
                    }
                    ui.label("–");
                    let cur = ev.end.format("%H:%M").to_string();
                    if let Some(s) = buffered_field(ui, "f_end", &mut self.buf_end, cur, 48.0)
                        && let Some(t) = parse_time(&s)
                    {
                        let mut end = ev.start.date().and_time(t);
                        if end <= ev.start {
                            end += TimeDelta::days(1);
                        }
                        ev.end = end;
                        changed = true;
                    }
                    let mins = ev.duration().num_minutes();
                    ui.weak(if mins % 60 == 0 { format!("{} h", mins / 60) } else { format!("{} h {} min", mins / 60, mins % 60) });
                });
                ui.end_row();
            }

            ui.label("Color");
            ui.horizontal(|ui| {
                for (i, (name, c)) in PALETTE.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                    ui.painter().circle_filled(r.center(), 8.0, *c);
                    if ev.color == i {
                        ui.painter().circle_stroke(r.center(), 9.5, Stroke::new(2.0, ui.visuals().text_color()));
                    }
                    if resp.on_hover_text(*name).clicked() {
                        ev.color = i;
                        changed = true;
                    }
                }
            });
            ui.end_row();
        });

        ui.add_space(8.0);
        ui.label("Notas");
        changed |= ui
            .add(TextEdit::multiline(&mut ev.notes).desired_rows(6).desired_width(f32::INFINITY))
            .changed();

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button("Eliminar").clicked() {
                delete = true;
            }
            if ui.button("Cerrar").clicked() {
                self.selected = None;
            }
        });

        if changed {
            self.store.dirty = true;
        }
        if delete {
            self.delete_selected();
        }
    }

    // ───────────────────────── Rejilla del calendario ─────────────────────────

    fn calendar(&mut self, ui: &mut Ui) {
        let days = self.visible_days();
        let n = days.len();
        let width = ui.available_width();
        let col_w = ((width - GUTTER) / n as f32).max(40.0);
        let t = today();
        let vis = ui.visuals().clone();
        let line = vis.widgets.noninteractive.bg_stroke;

        // Cabecera con los días
        let (hdr, _) = ui.allocate_exact_size(vec2(width, HEADER_H), Sense::hover());
        let p = ui.painter_at(hdr);
        for (i, d) in days.iter().enumerate() {
            let x = hdr.left() + GUTTER + col_w * i as f32;
            let r = Rect::from_min_size(pos2(x, hdr.top()), vec2(col_w, HEADER_H));
            let resp = ui.interact(r, Id::unique(("hdr", *d)), Sense::click());
            let is_today = *d == t;
            let accent = PALETTE[2].1;
            let wd = DAYS_SHORT[d.weekday().num_days_from_monday() as usize];
            p.text(r.center_top() + vec2(0.0, 10.0), Align2::CENTER_CENTER, wd, FontId::proportional(11.0),
                if is_today { accent } else { vis.weak_text_color() });
            let num_c = r.center_top() + vec2(0.0, 30.0);
            if is_today {
                p.circle_filled(num_c, 13.0, accent);
            }
            p.text(num_c, Align2::CENTER_CENTER, d.day().to_string(), FontId::proportional(18.0),
                if is_today { Color32::WHITE } else { vis.text_color() });
            if resp.clicked() && self.view == View::Week {
                self.anchor = *d;
                self.view = View::Day;
            }
            resp.on_hover_cursor(CursorIcon::PointingHand);
        }

        self.all_day_strip(ui, &days, width, col_w);

        let (sep, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
        ui.painter().hline(sep.x_range(), sep.center().y, line);

        let mut sa = ScrollArea::vertical().auto_shrink(false).scroll_source(egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..egui::scroll_area::ScrollSource::ALL });
        if !self.scrolled_initial {
            sa = sa.vertical_scroll_offset(7.5 * HOUR_H);
            self.scrolled_initial = true;
        }
        sa.show(ui, |ui| self.timed_grid(ui, &days, col_w));
    }

    fn all_day_strip(&mut self, ui: &mut Ui, days: &[NaiveDate], width: f32, col_w: f32) {
        const ROW: f32 = 20.0;
        let per_day: Vec<Vec<(u64, String, Color32)>> = days
            .iter()
            .map(|d| {
                let mut v: Vec<&Event> = self.store.events.iter().filter(|e| e.all_day && e.touches(*d)).collect();
                v.sort_by_key(|e| (e.start, e.id));
                v.into_iter().map(|e| (e.id, e.title.clone(), event_color(e))).collect()
            })
            .collect();
        let rows = per_day.iter().map(|v| v.len()).max().unwrap_or(0);
        let h = (rows as f32 * (ROW + 2.0) + 6.0).max(24.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(width, h), Sense::click());
        let p = ui.painter_at(rect);
        p.text(rect.left_center() + vec2(GUTTER - 8.0, 0.0), Align2::RIGHT_CENTER, "todo el día",
            FontId::proportional(10.0), ui.visuals().weak_text_color());

        let mut hit = None;
        for (i, evs) in per_day.iter().enumerate() {
            let x = rect.left() + GUTTER + col_w * i as f32;
            for (j, (id, title, c)) in evs.iter().enumerate() {
                let r = Rect::from_min_size(pos2(x + 2.0, rect.top() + 3.0 + j as f32 * (ROW + 2.0)), vec2(col_w - 4.0, ROW));
                p.rect_filled(r, 4.0, c.gamma_multiply(if self.selected == Some(*id) { 1.0 } else { 0.85 }));
                let title = if title.is_empty() { "(Sin título)" } else { title };
                p.with_clip_rect(r.shrink(2.0)).text(r.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, title,
                    FontId::proportional(12.0), Color32::WHITE);
                if resp.hover_pos().is_some_and(|pos| r.contains(pos)) {
                    hit = Some(*id);
                }
            }
        }
        if resp.clicked() {
            self.selected = hit;
        }
        if resp.double_clicked() && hit.is_none()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let i = ((pos.x - rect.left() - GUTTER) / col_w).floor();
            if i >= 0.0 && (i as usize) < days.len() {
                let d = days[i as usize];
                self.new_event(midnight(d), midnight(d), true);
            }
        }
    }

    fn timed_grid(&mut self, ui: &mut Ui, days: &[NaiveDate], col_w: f32) {
        let n = days.len();
        let (rect, resp) = ui.allocate_exact_size(vec2(GUTTER + col_w * n as f32, 24.0 * HOUR_H), Sense::click_and_drag());
        let vis = ui.visuals().clone();
        let line = vis.widgets.noninteractive.bg_stroke;
        let col_x = |i: usize| rect.left() + GUTTER + col_w * i as f32;
        let y_of = |min: i64| rect.top() + min as f32 / 60.0 * HOUR_H;

        // Posición del puntero → (día, minutos desde medianoche sin redondear)
        let pos_to = |p: Pos2| -> (NaiveDate, i64) {
            let i = (((p.x - rect.left() - GUTTER) / col_w).floor().max(0.0) as usize).min(n - 1);
            let m = (((p.y - rect.top()) / HOUR_H * 60.0) as i64).clamp(0, 24 * 60);
            (days[i], m)
        };

        // ── Calcular cajas de eventos (con columnas para solapamientos) ──
        let mut boxes: Vec<EvBox> = Vec::new();
        for (i, d) in days.iter().enumerate() {
            let mut segs: Vec<(u64, i64, i64, bool)> = self
                .store
                .events
                .iter()
                .filter(|e| !e.all_day && e.touches(*d))
                .map(|e| {
                    let s = mins_of(e.start, *d).max(0);
                    let en = mins_of(e.end, *d).min(24 * 60);
                    (e.id, s, en.max(s + SNAP_MIN), mins_of(e.end, *d) <= 24 * 60)
                })
                .collect();
            segs.sort_by_key(|s| (s.1, -(s.2 - s.1)));

            let mut cols: Vec<usize> = vec![0; segs.len()];
            let mut ncols: Vec<usize> = vec![1; segs.len()];
            let mut col_end: Vec<i64> = Vec::new();
            let mut cluster_start = 0;
            let mut cluster_end = i64::MIN;
            for k in 0..=segs.len() {
                if k == segs.len() || segs[k].1 >= cluster_end {
                    for c in &mut ncols[cluster_start..k] {
                        *c = col_end.len().max(1);
                    }
                    col_end.clear();
                    cluster_start = k;
                    if k == segs.len() {
                        break;
                    }
                }
                let (_, s, e, _) = segs[k];
                let c = col_end.iter().position(|&ce| ce <= s).unwrap_or_else(|| {
                    col_end.push(0);
                    col_end.len() - 1
                });
                col_end[c] = e;
                cols[k] = c;
                cluster_end = if k == cluster_start { e } else { cluster_end.max(e) };
            }
            for (k, (id, s, e, is_end)) in segs.into_iter().enumerate() {
                let w = (col_w - 6.0) / ncols[k] as f32;
                let x0 = col_x(i) + 1.0 + w * cols[k] as f32;
                let r = Rect::from_min_max(pos2(x0, y_of(s) + 1.0), pos2(x0 + w - 1.0, (y_of(e) - 1.0).max(y_of(s) + 18.0)));
                boxes.push(EvBox { id, rect: r, is_end });
            }
        }
        let hit = |p: Pos2| -> Option<(u64, bool)> {
            boxes.iter().rev().find(|b| b.rect.contains(p)).map(|b| (b.id, b.is_end && p.y > b.rect.bottom() - 6.0))
        };

        // ── Interacción ──
        if let Some(hp) = resp.hover_pos() {
            match (&self.drag, hit(hp)) {
                (Some(Drag::Resize { .. }), _) | (None, Some((_, true))) => ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical),
                (Some(Drag::Move { .. }), _) => ui.ctx().set_cursor_icon(CursorIcon::Grabbing),
                (None, Some(_)) => ui.ctx().set_cursor_icon(CursorIcon::PointingHand),
                _ => {}
            }
        }
        if resp.drag_started()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            self.drag = match hit(origin) {
                Some((id, true)) => Some(Drag::Resize { id }),
                Some((id, false)) => {
                    self.selected = Some(id);
                    let (d, m) = pos_to(origin);
                    let start = self.store.events.iter().find(|e| e.id == id).map(|e| e.start);
                    start.map(|s| Drag::Move { id, offset: midnight(d) + TimeDelta::minutes(m) - s })
                }
                None => {
                    let (day, m) = pos_to(origin);
                    let a = m / SNAP_MIN * SNAP_MIN;
                    Some(Drag::Create { day, a, b: a + SNAP_MIN })
                }
            };
        }
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            let (d, m) = pos_to(p);
            let pointer = midnight(d) + TimeDelta::minutes(m);
            let snap = |dt: NaiveDateTime| {
                let mm = mins_of(dt, dt.date());
                midnight(dt.date()) + TimeDelta::minutes(((mm as f64 / SNAP_MIN as f64).round() as i64) * SNAP_MIN)
            };
            match &mut self.drag {
                Some(Drag::Create { day, a, b }) => {
                    let m = if d == *day { m } else if d > *day { 24 * 60 } else { 0 };
                    let a0 = *a / SNAP_MIN * SNAP_MIN;
                    *b = if m >= a0 { ((m + SNAP_MIN - 1) / SNAP_MIN * SNAP_MIN).max(a0 + SNAP_MIN) } else { m / SNAP_MIN * SNAP_MIN };
                }
                Some(Drag::Move { id, offset }) => {
                    let (id, offset) = (*id, *offset);
                    if let Some(ev) = self.store.get_mut(id) {
                        let dur = ev.duration();
                        let ns = snap(pointer - offset);
                        if ns != ev.start {
                            ev.start = ns;
                            ev.end = ns + dur;
                            self.store.dirty = true;
                        }
                    }
                }
                Some(Drag::Resize { id }) => {
                    let id = *id;
                    if let Some(ev) = self.store.get_mut(id) {
                        let ne = snap(pointer).max(ev.start + TimeDelta::minutes(SNAP_MIN));
                        if ne != ev.end {
                            ev.end = ne;
                            self.store.dirty = true;
                        }
                    }
                }
                None => {}
            }
        }
        if resp.drag_stopped()
            && let Some(Drag::Create { day, a, b }) = self.drag.take()
        {
            let (s, e) = if b > a { (a, b) } else { (b, a + SNAP_MIN) };
            self.new_event(midnight(day) + TimeDelta::minutes(s), midnight(day) + TimeDelta::minutes(e), false);
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
        if resp.clicked()
            && let Some(p) = resp.interact_pointer_pos()
        {
            self.selected = hit(p).map(|h| h.0);
        }
        if resp.double_clicked()
            && let Some(p) = resp.interact_pointer_pos()
            && hit(p).is_none()
        {
            let (d, m) = pos_to(p);
            let s = midnight(d) + TimeDelta::minutes(m / 30 * 30);
            self.new_event(s, s + TimeDelta::hours(1), false);
        }

        // ── Pintar ──
        let p = ui.painter_at(rect);
        let t = today();
        for (i, d) in days.iter().enumerate() {
            if *d == t {
                let r = Rect::from_min_size(pos2(col_x(i), rect.top()), vec2(col_w, rect.height()));
                p.rect_filled(r, 0.0, vis.selection.bg_fill.gamma_multiply(0.08));
            }
        }
        for h in 0..24 {
            let y = y_of(h * 60);
            if h > 0 {
                p.text(pos2(rect.left() + GUTTER - 8.0, y), Align2::RIGHT_CENTER, format!("{h:02}:00"),
                    FontId::proportional(10.0), vis.weak_text_color());
            }
            p.hline(rect.left() + GUTTER..=rect.right(), y, line);
        }
        for i in 0..=n {
            p.vline(col_x(i), rect.y_range(), line);
        }

        for b in &boxes {
            let Some(ev) = self.store.events.iter().find(|e| e.id == b.id) else { continue };
            let c = event_color(ev);
            let selected = self.selected == Some(ev.id);
            let fill = if selected { c } else { c.gamma_multiply(0.82) };
            p.rect_filled(b.rect, CornerRadius::same(4), fill);
            p.rect_stroke(b.rect, CornerRadius::same(4), Stroke::new(1.0, vis.panel_fill), StrokeKind::Outside);
            if selected {
                p.rect_stroke(b.rect, CornerRadius::same(4), Stroke::new(2.0, vis.text_color()), StrokeKind::Outside);
            }
            let clip = p.with_clip_rect(b.rect.shrink(3.0));
            let title = if ev.title.is_empty() { "(Sin título)" } else { &ev.title };
            let time = format!("{} – {}", ev.start.format("%H:%M"), ev.end.format("%H:%M"));
            if b.rect.height() < 34.0 {
                clip.text(b.rect.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, format!("{title}, {}", ev.start.format("%H:%M")),
                    FontId::proportional(11.0), Color32::WHITE);
            } else {
                let g = ui.painter().layout(title.to_string(), FontId::proportional(12.0), Color32::WHITE, b.rect.width() - 10.0);
                let th = g.size().y;
                clip.galley(b.rect.left_top() + vec2(5.0, 3.0), g, Color32::WHITE);
                clip.text(b.rect.left_top() + vec2(5.0, 5.0 + th), Align2::LEFT_TOP, time, FontId::proportional(10.5),
                    Color32::from_white_alpha(220));
            }
        }

        if let Some(Drag::Create { day, a, b }) = &self.drag
            && let Some(i) = days.iter().position(|d| d == day)
        {
            let (s, e) = if b > a { (*a, *b) } else { (*b, *a + SNAP_MIN) };
            let r = Rect::from_min_max(pos2(col_x(i) + 1.0, y_of(s)), pos2(col_x(i) + col_w - 5.0, y_of(e)));
            p.rect_filled(r, 4.0, PALETTE[0].1.gamma_multiply(0.5));
            p.text(r.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP,
                format!("{:02}:{:02} – {:02}:{:02}", s / 60, s % 60, e / 60 % 24, e % 60),
                FontId::proportional(11.0), Color32::WHITE);
        }

        // Línea de "ahora"
        let nw = now();
        if let Some(i) = days.iter().position(|d| *d == nw.date()) {
            let y = y_of(mins_of(nw, nw.date()));
            let red = PALETTE[2].1;
            p.hline(col_x(i)..=col_x(i) + col_w, y, Stroke::new(2.0, red));
            p.circle_filled(pos2(col_x(i), y), 4.5, red);
        }
    }
}

impl eframe::App for CalendarApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.shortcuts(&ctx);

        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(6.0);
            self.top_bar(ui);
            ui.add_space(6.0);
        });
        egui::Panel::left("sidebar").resizable(false).exact_size(230.0).show(ui, |ui| self.sidebar(ui));
        if self.selected.is_some() {
            egui::Panel::right("editor").resizable(true).default_size(300.0).show(ui, |ui| self.editor(ui));
        }
        egui::CentralPanel::default_margins().show(ui, |ui| self.calendar(ui));

        // Guardar cuando no se está escribiendo ni arrastrando.
        if self.store.dirty && self.drag.is_none() && !ctx.egui_wants_keyboard_input() {
            self.store.save();
        }
        // egui solo repinta ante eventos; refrescar cada minuto para la línea de "ahora".
        ctx.request_repaint_after(std::time::Duration::from_secs(30));
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        self.store.save();
    }
}
