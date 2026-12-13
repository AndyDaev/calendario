//! Modelo de datos y persistencia en un archivo JSON local.

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Event {
    pub id: u64,
    pub title: String,
    /// Inicio en hora local. En eventos de día completo solo cuenta la fecha.
    pub start: NaiveDateTime,
    /// Fin en hora local. En eventos de día completo es el último día (inclusive).
    pub end: NaiveDateTime,
    #[serde(default)]
    pub all_day: bool,
    #[serde(default)]
    pub color: usize,
    #[serde(default)]
    pub notes: String,
    /// UID de iCalendar, para no duplicar eventos al reimportar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
}

impl Event {
    pub fn duration(&self) -> TimeDelta {
        self.end - self.start
    }

    /// ¿El evento ocupa (aunque sea en parte) este día?
    pub fn touches(&self, day: NaiveDate) -> bool {
        if self.all_day {
            self.start.date() <= day && day <= self.end.date()
        } else {
            let d0 = day.and_hms_opt(0, 0, 0).unwrap();
            let d1 = d0 + TimeDelta::days(1);
            self.start < d1 && self.end > d0
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct FileData {
    next_id: u64,
    events: Vec<Event>,
}

pub struct Store {
    pub events: Vec<Event>,
    next_id: u64,
    path: PathBuf,
    pub dirty: bool,
}

impl Store {
    pub fn default_path() -> PathBuf {
        if let Ok(p) = std::env::var("CALENDARIO_DATA") {
            return PathBuf::from(p);
        }
        directories::ProjectDirs::from("", "", "calendario")
            .map(|d| d.data_dir().join("events.json"))
            .unwrap_or_else(|| PathBuf::from("events.json"))
    }

    pub fn load(path: PathBuf) -> Self {
        let data: FileData = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| match serde_json::from_str(&s) {
                Ok(d) => Some(d),
                Err(e) => {
                    eprintln!("No se pudo leer {}: {e}", path.display());
                    None
                }
            })
            .unwrap_or_default();
        let next_id = data
            .next_id
            .max(data.events.iter().map(|e| e.id + 1).max().unwrap_or(1));
        Self { events: data.events, next_id, path, dirty: false }
    }

    /// Guarda de forma atómica (escribe a un temporal y renombra).
    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        let data = FileData { next_id: self.next_id, events: self.events.clone() };
        let result = (|| -> std::io::Result<()> {
            if let Some(dir) = self.path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = self.path.with_extension("json.tmp");
            std::fs::write(&tmp, serde_json::to_vec_pretty(&data)?)?;
            std::fs::rename(&tmp, &self.path)
        })();
        match result {
            Ok(()) => self.dirty = false,
            Err(e) => eprintln!("Error al guardar {}: {e}", self.path.display()),
        }
    }

    pub fn add(&mut self, mut ev: Event) -> u64 {
        ev.id = self.next_id;
        self.next_id += 1;
        let id = ev.id;
        self.events.push(ev);
        self.dirty = true;
        id
    }

    pub fn remove(&mut self, id: u64) {
        self.events.retain(|e| e.id != id);
        self.dirty = true;
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.events.iter().position(|e| e.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Event> {
        self.events.iter_mut().find(|e| e.id == id)
    }

    pub fn has_uid(&self, uid: &str) -> bool {
        self.events.iter().any(|e| e.uid.as_deref() == Some(uid))
    }
}
