use crate::db::sqlite::CaseDeadline;

/// Dosya sürelerinden RFC 5545 uyumlu `.ics` takvim metni üretir (3 gün ve 1 gün önce hatırlatmalı).
pub fn build_ics_calendar(deadlines: &[CaseDeadline]) -> String {
    let mut out = String::new();
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();

    push_line(&mut out, "BEGIN:VCALENDAR");
    push_line(&mut out, "VERSION:2.0");
    push_line(&mut out, "PRODID:-//Kukla//Hukuk Calisma Alani//TR");
    push_line(&mut out, "CALSCALE:GREGORIAN");
    push_line(&mut out, "METHOD:PUBLISH");

    for dl in deadlines {
        let compact_date = dl.due_date.replace('-', "");
        if compact_date.len() != 8 || !compact_date.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let kind_label = match dl.kind.as_str() {
            "durusma" => "Duruşma",
            "kesin_sure" => "Kesin Süre",
            "istinaf" => "İstinaf",
            "temyiz" => "Temyiz",
            _ => "Süre",
        };
        let summary = escape_ics(&format!("[{}] {} — {}", kind_label, dl.title, dl.folder_title));
        let desc = escape_ics(&format!(
            "Dosya: {}\nTür: {}\nNot: {}",
            dl.folder_title, kind_label, dl.note
        ));

        push_line(&mut out, "BEGIN:VEVENT");
        push_line(&mut out, &format!("UID:kukla-deadline-{}@local", dl.id));
        push_line(&mut out, &format!("DTSTAMP:{}", stamp));
        push_line(&mut out, &format!("DTSTART;VALUE=DATE:{}", compact_date));
        push_line(&mut out, &format!("SUMMARY:{}", summary));
        push_line(&mut out, &format!("DESCRIPTION:{}", desc));

        push_alarm(&mut out, "-P3D", &summary);
        push_alarm(&mut out, "-P1D", &summary);
        push_line(&mut out, "END:VEVENT");
    }

    push_line(&mut out, "END:VCALENDAR");
    out
}

fn push_alarm(out: &mut String, trigger: &str, summary: &str) {
    push_line(out, "BEGIN:VALARM");
    push_line(out, "ACTION:DISPLAY");
    push_line(out, &format!("DESCRIPTION:Hatırlatma: {}", summary));
    push_line(out, &format!("TRIGGER:{}", trigger));
    push_line(out, "END:VALARM");
}

fn push_line(out: &mut String, line: &str) {
    out.push_str(line);
    out.push_str("\r\n");
}

fn escape_ics(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\r', "")
        .replace('\n', "\\n")
}
