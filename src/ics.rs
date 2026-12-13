//! Importador mínimo de iCalendar (.ics), p. ej. exportado desde Google Calendar.
//! Soporta SUMMARY, DESCRIPTION, DTSTART, DTEND, UID y eventos de día completo.
//! Las repeticiones (RRULE) no se expanden: solo se importa la primera ocurrencia.

use crate::model::Event;
use chrono::{Local, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Utc};

enum When {
    Date(NaiveDate),
    DateTime(NaiveDateTime),
}

fn parse_when(params: &str, value: &str) -> Option<When> {
    let value = value.trim();
    if params.contains("VALUE=DATE") && !params.contains("VALUE=DATE-TIME") || value.len() == 8 {
        return NaiveDate::parse_from_str(value, "%Y%m%d").ok().map(When::Date);
    }
    if let Some(v) = value.strip_suffix('Z') {
        let utc = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?;
        let local = Utc.from_utc_datetime(&utc).with_timezone(&Local);
        return Some(When::DateTime(local.naive_local()));
    }
    // Hora "flotante" o con TZID: se asume hora local.
    NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S").ok().map(When::DateTime)
}

fn unescape(s: &str) -> String {
    s.replace("\\n", "\n").replace("\\N", "\n").replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\")
}

pub fn parse(text: &str) -> Vec<Event> {
    // "Desplegar" líneas: las que empiezan por espacio continúan la anterior.
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        if (raw.starts_with(' ') || raw.starts_with('\t')) && !lines.is_empty() {
            lines.last_mut().unwrap().push_str(&raw[1..]);
        } else {
            lines.push(raw.to_string());
        }
    }

    let mut out = Vec::new();
    let mut cur: Option<(Option<String>, Option<String>, Option<When>, Option<When>, Option<String>)> = None;
    for line in &lines {
        let Some((key, value)) = line.split_once(':') else { continue };
        let (name, params) = key.split_once(';').unwrap_or((key, ""));
        match (name.to_ascii_uppercase().as_str(), value) {
            ("BEGIN", "VEVENT") => cur = Some((None, None, None, None, None)),
            ("END", "VEVENT") => {
                if let Some((title, notes, start, end, uid)) = cur.take() {
                    if let Some(ev) = build(title, notes, start, end, uid) {
                        out.push(ev);
                    }
                }
            }
            ("SUMMARY", v) => if let Some(c) = cur.as_mut() { c.0 = Some(unescape(v)) },
            ("DESCRIPTION", v) => if let Some(c) = cur.as_mut() { c.1 = Some(unescape(v)) },
            ("DTSTART", v) => if let Some(c) = cur.as_mut() { c.2 = parse_when(params, v) },
            ("DTEND", v) => if let Some(c) = cur.as_mut() { c.3 = parse_when(params, v) },
            ("UID", v) => if let Some(c) = cur.as_mut() { c.4 = Some(v.to_string()) },
            _ => {}
        }
    }
    out
}

fn build(
    title: Option<String>,
    notes: Option<String>,
    start: Option<When>,
    end: Option<When>,
    uid: Option<String>,
) -> Option<Event> {
    let midnight = |d: NaiveDate| d.and_hms_opt(0, 0, 0).unwrap();
    let (start, end, all_day) = match (start?, end) {
        (When::Date(s), Some(When::Date(e))) => {
            // En iCalendar el DTEND de día completo es exclusivo.
            let last = (e - TimeDelta::days(1)).max(s);
            (midnight(s), midnight(last), true)
        }
        (When::Date(s), _) => (midnight(s), midnight(s), true),
        (When::DateTime(s), Some(When::DateTime(e))) if e > s => (s, e, false),
        (When::DateTime(s), _) => (s, s + TimeDelta::hours(1), false),
    };
    Some(Event {
        id: 0,
        title: title.unwrap_or_default(),
        start,
        end,
        all_day,
        color: 0,
        notes: notes.unwrap_or_default(),
        uid,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_ics() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:abc\r\nSUMMARY:Reunión\\, equipo\r\n\
                   DTSTART:20261214T100000\r\nDTEND:20261214T113000\r\nEND:VEVENT\r\n\
                   BEGIN:VEVENT\r\nSUMMARY:Vacaciones\r\nDTSTART;VALUE=DATE:20261224\r\n\
                   DTEND;VALUE=DATE:20261227\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let evs = parse(ics);
        assert_eq!(evs.len(), 2);
        assert_eq!(evs[0].title, "Reunión, equipo");
        assert_eq!(evs[0].duration(), TimeDelta::minutes(90));
        assert!(evs[1].all_day);
        assert_eq!(evs[1].end.date(), NaiveDate::from_ymd_opt(2026, 12, 26).unwrap());
    }
}
