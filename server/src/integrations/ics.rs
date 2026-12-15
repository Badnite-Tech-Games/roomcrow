//! iCalendar (RFC 5545) parsing and recurrence expansion, plus the per-room feed sync.
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Weekday};
use chrono_tz::Tz;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug)]
pub enum Zone {
    Utc,
    Tz(Tz),
    Local,
}

fn pick<T: TimeZone>(tz: &T, n: NaiveDateTime) -> i64 {
    tz.from_local_datetime(&n)
        .earliest()
        .or_else(|| n.checked_add_signed(Duration::hours(1)).and_then(|m| tz.from_local_datetime(&m).earliest())) // clock-change gap
        .map(|d| d.timestamp())
        .unwrap_or_else(|| n.and_utc().timestamp())
}

impl Zone {
    pub fn to_utc(self, n: NaiveDateTime) -> i64 {
        match self {
            Zone::Utc => n.and_utc().timestamp(),
            Zone::Tz(z) => pick(&z, n),
            Zone::Local => pick(&chrono::Local, n),
        }
    }
}

/// Windows zone names (Outlook/Exchange) to IANA.
fn windows_zone(n: &str) -> Option<&'static str> {
    Some(match n {
        "W. Europe Standard Time" => "Europe/Berlin",
        "Turkey Standard Time" => "Europe/Istanbul",
        "GMT Standard Time" => "Europe/London",
        "Greenwich Standard Time" => "Atlantic/Reykjavik",
        "Romance Standard Time" => "Europe/Paris",
        "Central Europe Standard Time" => "Europe/Budapest",
        "Central European Standard Time" => "Europe/Warsaw",
        "E. Europe Standard Time" => "Europe/Chisinau",
        "FLE Standard Time" => "Europe/Kiev",
        "GTB Standard Time" => "Europe/Bucharest",
        "Russian Standard Time" => "Europe/Moscow",
        "Eastern Standard Time" => "America/New_York",
        "Central Standard Time" => "America/Chicago",
        "Mountain Standard Time" => "America/Denver",
        "US Mountain Standard Time" => "America/Phoenix",
        "Pacific Standard Time" => "America/Los_Angeles",
        "Atlantic Standard Time" => "America/Halifax",
        "Canada Central Standard Time" => "America/Regina",
        "E. South America Standard Time" => "America/Sao_Paulo",
        "Hawaiian Standard Time" => "Pacific/Honolulu",
        "UTC" | "Coordinated Universal Time" => "UTC",
        "India Standard Time" => "Asia/Kolkata",
        "China Standard Time" => "Asia/Shanghai",
        "Tokyo Standard Time" => "Asia/Tokyo",
        "Korea Standard Time" => "Asia/Seoul",
        "Singapore Standard Time" => "Asia/Singapore",
        "SE Asia Standard Time" => "Asia/Bangkok",
        "Arab Standard Time" => "Asia/Riyadh",
        "Arabian Standard Time" => "Asia/Dubai",
        "Arabic Standard Time" => "Asia/Baghdad",
        "Israel Standard Time" => "Asia/Jerusalem",
        "Iran Standard Time" => "Asia/Tehran",
        "Pakistan Standard Time" => "Asia/Karachi",
        "Azerbaijan Standard Time" => "Asia/Baku",
        "Georgian Standard Time" => "Asia/Tbilisi",
        "Egypt Standard Time" => "Africa/Cairo",
        "South Africa Standard Time" => "Africa/Johannesburg",
        "AUS Eastern Standard Time" => "Australia/Sydney",
        "New Zealand Standard Time" => "Pacific/Auckland",
        _ => return None,
    })
}

pub fn zone_by_name(name: &str) -> Option<Zone> {
    let n = name.trim().trim_matches('"');
    if let Ok(z) = n.parse::<Tz>() {
        return Some(Zone::Tz(z));
    }
    // Some producers prefix a path: "/freeassociation.sourceforge.net/Europe/Berlin".
    let segs: Vec<&str> = n.split('/').collect();
    if segs.len() > 2 {
        if let Ok(z) = segs[segs.len() - 2..].join("/").parse::<Tz>() {
            return Some(Zone::Tz(z));
        }
    }
    windows_zone(n).and_then(|w| w.parse::<Tz>().ok()).map(Zone::Tz)
}

#[derive(Clone, Debug)]
pub struct DtVal {
    pub n: NaiveDateTime,
    pub zone: Zone,
    pub date_only: bool,
}

impl DtVal {
    pub fn utc(&self) -> i64 {
        self.zone.to_utc(self.n)
    }
}

fn parse_dt(value: &str, params: &[(String, String)], default: Zone) -> Option<DtVal> {
    let v = value.trim();
    let date_only = params.iter().any(|(k, val)| k == "VALUE" && val.eq_ignore_ascii_case("DATE")) || v.len() == 8;
    if date_only {
        let d = NaiveDate::parse_from_str(v.get(..8)?, "%Y%m%d").ok()?;
        return Some(DtVal { n: d.and_time(NaiveTime::MIN), zone: default, date_only: true });
    }
    let (body, z) = match v.strip_suffix('Z') {
        Some(b) => (b, Some(Zone::Utc)),
        None => (v, None),
    };
    let n = NaiveDateTime::parse_from_str(body, "%Y%m%dT%H%M%S").ok()?;
    let zone = z.or_else(|| params.iter().find(|(k, _)| k == "TZID").and_then(|(_, t)| zone_by_name(t))).unwrap_or(default);
    Some(DtVal { n, zone, date_only: false })
}

fn parse_duration(s: &str) -> Option<i64> {
    let (neg, s) = match s.trim().strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.trim().trim_start_matches('+')),
    };
    let s = s.strip_prefix('P')?;
    let (mut total, mut num, mut time) = (0i64, String::new(), false);
    for c in s.chars() {
        match c {
            'T' => time = true,
            '0'..='9' => num.push(c),
            _ => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                let unit = match (c, time) {
                    ('W', _) => 604800,
                    ('D', _) => 86400,
                    ('H', true) => 3600,
                    ('M', true) => 60,
                    ('S', true) => 1,
                    _ => return None,
                };
                total = total.checked_add(n.checked_mul(unit)?)?;
            }
        }
    }
    // Nothing longer than ten years is a meeting; keeps `start + duration` far from overflow.
    (total <= 3650 * 86400).then_some(if neg { -total } else { total })
}

#[derive(Debug, Default, Clone)]
pub struct VEv {
    pub uid: String,
    pub summary: String,
    pub organizer: Option<String>,
    pub organizer_email: Option<String>,
    /// (address, PARTSTAT) of every ATTENDEE, lower-case.
    pub attendees: Vec<(String, String)>,
    pub start: Option<DtVal>,
    pub end: Option<DtVal>,
    pub dur: Option<i64>,
    pub cancelled: bool,
    pub rrule: Option<String>,
    pub exdates: Vec<DtVal>,
    pub rid: Option<DtVal>,
    pub seq: i64,
}

#[derive(Debug, Default)]
pub struct Cal {
    pub method: Option<String>,
    pub events: Vec<VEv>,
}

struct Prop {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in text.lines() {
        if (l.starts_with(' ') || l.starts_with('\t')) && !out.is_empty() {
            out.last_mut().unwrap().push_str(&l[1..]);
        } else {
            out.push(l.to_string());
        }
    }
    out
}

fn parse_prop(line: &str) -> Option<Prop> {
    // The first ':' outside double quotes ends the name and parameters.
    let (mut q, mut colon) = (false, None);
    for (i, c) in line.char_indices() {
        match c {
            '"' => q = !q,
            ':' if !q => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let (head, value) = line.split_at(colon?);
    let value = value[1..].to_string();
    let mut parts = vec![];
    let (mut cur, mut q) = (String::new(), false);
    for c in head.chars() {
        match c {
            '"' => {
                q = !q;
                cur.push(c)
            }
            ';' if !q => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    parts.push(cur);
    let name = parts.remove(0).to_ascii_uppercase();
    let params = parts
        .iter()
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.to_ascii_uppercase(), v.trim_matches('"').to_string()))
        .collect();
    Some(Prop { name, params, value })
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n' | 'N') => out.push(' '),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

fn mailto(v: &str) -> String {
    let v = v.trim().to_ascii_lowercase();
    v.strip_prefix("mailto:").unwrap_or(&v).trim().to_string()
}

pub fn parse(text: &str) -> Cal {
    let lines = unfold(text);
    let mut default = Zone::Local;
    let mut cal = Cal::default();
    for l in &lines {
        if let Some(p) = parse_prop(l) {
            match p.name.as_str() {
                "X-WR-TIMEZONE" => default = zone_by_name(&p.value).unwrap_or(default),
                "METHOD" => cal.method = Some(p.value.trim().to_ascii_uppercase()),
                _ => {}
            }
        }
    }
    let (mut cur, mut depth): (Option<VEv>, u32) = (None, 0);
    for l in &lines {
        let up = l.trim().to_ascii_uppercase();
        if up == "BEGIN:VEVENT" {
            cur = Some(VEv::default());
            depth = 0;
            continue;
        }
        if up == "END:VEVENT" {
            if let Some(e) = cur.take() {
                cal.events.push(e);
            }
            continue;
        }
        let Some(e) = cur.as_mut() else { continue };
        if up.starts_with("BEGIN:") {
            depth += 1;
            continue;
        }
        if up.starts_with("END:") {
            depth = depth.saturating_sub(1);
            continue;
        }
        if depth > 0 {
            continue; // VALARM and friends
        }
        let Some(p) = parse_prop(l) else { continue };
        match p.name.as_str() {
            "UID" => e.uid = p.value.trim().to_string(),
            "SUMMARY" => e.summary = unescape(&p.value),
            "STATUS" => e.cancelled = p.value.trim().eq_ignore_ascii_case("CANCELLED"),
            "SEQUENCE" => e.seq = p.value.trim().parse().unwrap_or(0),
            "DTSTART" => e.start = parse_dt(&p.value, &p.params, default),
            "DTEND" => e.end = parse_dt(&p.value, &p.params, default),
            "DURATION" => e.dur = parse_duration(&p.value),
            "RRULE" => e.rrule = Some(p.value.trim().to_string()),
            "RECURRENCE-ID" => e.rid = parse_dt(&p.value, &p.params, default),
            "EXDATE" => e.exdates.extend(p.value.split(',').filter_map(|v| parse_dt(v, &p.params, default))),
            "ORGANIZER" => {
                e.organizer = p.params.iter().find(|(k, _)| k == "CN").map(|(_, v)| unescape(v)).filter(|s| !s.is_empty());
                e.organizer_email = Some(mailto(&p.value)).filter(|s| s.contains('@'));
            }
            "ATTENDEE" => {
                let st = p.params.iter().find(|(k, _)| k == "PARTSTAT").map(|(_, v)| v.to_ascii_uppercase()).unwrap_or_default();
                e.attendees.push((mailto(&p.value), st));
            }
            _ => {}
        }
    }
    cal
}

// ---------- recurrence ----------

#[derive(Clone, Copy, PartialEq)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

struct Rule {
    freq: Freq,
    interval: i64,
    count: Option<usize>,
    until: Option<DtVal>,
    byday: Vec<(Option<i32>, Weekday)>,
    bymonthday: Vec<i32>,
}

fn parse_weekday(s: &str) -> Option<(Option<i32>, Weekday)> {
    let s = s.trim();
    let split = s.len().checked_sub(2)?;
    // get(): a multi-byte character (e.g. "ÇA") must not split mid-char; untrusted feed/mail text.
    let wd = match s.get(split..)? {
        "MO" => Weekday::Mon,
        "TU" => Weekday::Tue,
        "WE" => Weekday::Wed,
        "TH" => Weekday::Thu,
        "FR" => Weekday::Fri,
        "SA" => Weekday::Sat,
        "SU" => Weekday::Sun,
        _ => return None,
    };
    let ord = if split == 0 { None } else { s[..split].parse().ok() };
    Some((ord, wd))
}

fn parse_rule(s: &str, default: Zone) -> Option<Rule> {
    let mut r = Rule { freq: Freq::Daily, interval: 1, count: None, until: None, byday: vec![], bymonthday: vec![] };
    let mut have_freq = false;
    for kv in s.split(';') {
        let (k, v) = kv.split_once('=')?;
        match k.to_ascii_uppercase().as_str() {
            "FREQ" => {
                have_freq = true;
                r.freq = match v.to_ascii_uppercase().as_str() {
                    "DAILY" => Freq::Daily,
                    "WEEKLY" => Freq::Weekly,
                    "MONTHLY" => Freq::Monthly,
                    "YEARLY" => Freq::Yearly,
                    _ => return None,
                }
            }
            // Capped: a huge INTERVAL would overflow the date arithmetic below (panic = abort in release).
            "INTERVAL" => r.interval = v.parse::<i64>().ok()?.clamp(1, 1000),
            "COUNT" => r.count = v.parse().ok(),
            "UNTIL" => r.until = parse_dt(v, &[], default),
            "BYDAY" => r.byday = v.split(',').filter_map(parse_weekday).collect(),
            "BYMONTHDAY" => r.bymonthday = v.split(',').filter_map(|x| x.parse().ok()).collect(),
            _ => {}
        }
    }
    have_freq.then_some(r)
}

fn days_in_month(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    // At the edge of the supported calendar there is no next month: 31 is safe, invalid days are filtered later.
    match (NaiveDate::from_ymd_opt(ny, nm, 1), NaiveDate::from_ymd_opt(y, m, 1)) {
        (Some(a), Some(b)) => (a - b).num_days() as u32,
        _ => 31,
    }
}

fn nth_weekday(y: i32, m: u32, ord: Option<i32>, wd: Weekday) -> Vec<NaiveDate> {
    let all: Vec<NaiveDate> = (1..=days_in_month(y, m)).filter_map(|d| NaiveDate::from_ymd_opt(y, m, d)).filter(|d| d.weekday() == wd).collect();
    match ord {
        None => all,
        Some(o) if o > 0 => all.get(o as usize - 1).copied().into_iter().collect(),
        Some(o) if o < 0 => all.len().checked_sub(o.unsigned_abs() as usize).and_then(|i| all.get(i).copied()).into_iter().collect(),
        _ => vec![],
    }
}

/// Wall-clock start times of a rule, from `start` up to `limit` (COUNT applied here).
fn generate(r: &Rule, start: NaiveDateTime, limit: NaiveDateTime) -> Vec<NaiveDateTime> {
    const CAP: usize = 20_000;
    let t = start.time();
    let d0 = start.date();
    let mut out = vec![];
    for k in 0..200_000i64 {
        // (nominal date of the period, its candidate dates)
        let (base, mut days): (NaiveDate, Vec<NaiveDate>) = match r.freq {
            // Checked date steps: a DTSTART at the end of the calendar must end the loop, not panic.
            Freq::Daily => {
                let Some(d) = d0.checked_add_signed(Duration::days(k * r.interval)) else { break };
                (d, if r.byday.is_empty() || r.byday.iter().any(|(_, w)| *w == d.weekday()) { vec![d] } else { vec![] })
            }
            Freq::Weekly => {
                let Some(ws) = d0
                    .checked_sub_signed(Duration::days(d0.weekday().num_days_from_monday() as i64))
                    .and_then(|d| d.checked_add_signed(Duration::days(7 * k * r.interval)))
                else {
                    break;
                };
                let wds: Vec<Weekday> = if r.byday.is_empty() { vec![d0.weekday()] } else { r.byday.iter().map(|(_, w)| *w).collect() };
                (ws, wds.iter().filter_map(|w| ws.checked_add_signed(Duration::days(w.num_days_from_monday() as i64))).collect())
            }
            Freq::Monthly => {
                let m0 = d0.year() as i64 * 12 + d0.month0() as i64 + k * r.interval;
                let (y, m) = ((m0.div_euclid(12)) as i32, (m0.rem_euclid(12)) as u32 + 1);
                let Some(first) = NaiveDate::from_ymd_opt(y, m, 1) else { break };
                let dim = days_in_month(y, m) as i32;
                let c: Vec<NaiveDate> = if !r.bymonthday.is_empty() {
                    r.bymonthday
                        .iter()
                        .filter_map(|&d| if d > 0 { Some(d) } else { Some(dim + 1 + d) })
                        .filter(|d| (1..=dim).contains(d))
                        .filter_map(|d| NaiveDate::from_ymd_opt(y, m, d as u32))
                        .collect()
                } else if !r.byday.is_empty() {
                    r.byday.iter().flat_map(|(o, w)| nth_weekday(y, m, *o, *w)).collect()
                } else {
                    NaiveDate::from_ymd_opt(y, m, d0.day()).into_iter().collect()
                };
                (first, c)
            }
            Freq::Yearly => {
                let y = d0.year() + (k * r.interval) as i32;
                (NaiveDate::from_ymd_opt(y, 1, 1).unwrap_or(d0), NaiveDate::from_ymd_opt(y, d0.month(), d0.day()).into_iter().collect())
            }
        };
        if base.and_time(t) > limit && base > d0 {
            break;
        }
        days.sort();
        for d in days {
            let n = d.and_time(t);
            if n < start {
                continue;
            }
            if n > limit || out.len() >= CAP || r.count.is_some_and(|c| out.len() >= c) {
                return out;
            }
            out.push(n);
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Occ {
    pub uid: String,
    pub title: String,
    pub organizer: Option<String>,
    pub start: i64,
    pub end: i64,
}

fn span(e: &VEv) -> Option<i64> {
    let s = e.start.as_ref()?;
    let secs = match (&e.end, e.dur) {
        (Some(en), _) => en.utc() - s.utc(),
        (None, Some(d)) => d,
        (None, None) if s.date_only => 86400,
        _ => 0,
    };
    (secs > 0).then_some(secs)
}

/// Concrete meetings overlapping [from, to) (unix seconds), recurrences expanded.
pub fn expand(cal: &Cal, from: i64, to: i64) -> Vec<Occ> {
    let mut out = vec![];
    let overridden: HashSet<(String, i64)> =
        cal.events.iter().filter_map(|e| e.rid.as_ref().map(|r| (e.uid.clone(), r.utc()))).collect();
    let mk = |e: &VEv, start: i64, end: i64| Occ {
        uid: e.uid.clone(),
        title: if e.summary.is_empty() { "—".into() } else { e.summary.chars().take(80).collect() },
        organizer: e.organizer.clone(),
        start,
        end,
    };
    // Bounded work for a hostile feed: at most 2000 events are expanded.
    for e in cal.events.iter().take(2000) {
        let (Some(s), Some(sp)) = (&e.start, span(e)) else { continue };
        if e.rid.is_some() {
            if !e.cancelled && s.utc() + sp > from && s.utc() < to {
                out.push(mk(e, s.utc(), s.utc() + sp));
            }
            continue;
        }
        if e.cancelled {
            continue;
        }
        let rule = e.rrule.as_deref().and_then(|r| parse_rule(r, s.zone));
        let Some(rule) = rule else {
            if s.utc() + sp > from && s.utc() < to {
                out.push(mk(e, s.utc(), s.utc() + sp));
            }
            continue;
        };
        let limit = chrono::DateTime::from_timestamp(to, 0).map(|d| d.naive_utc()).unwrap_or(s.n);
        let limit = limit.checked_add_signed(Duration::days(1)).unwrap_or(limit);
        let ex: HashSet<i64> = e.exdates.iter().map(DtVal::utc).collect();
        let until = rule.until.as_ref().map(|u| {
            if u.date_only { u.n.checked_add_signed(Duration::days(1)).map_or(i64::MAX, |n| u.zone.to_utc(n) - 1) } else { u.utc() }
        });
        for n in generate(&rule, s.n, limit) {
            let st = s.zone.to_utc(n);
            if until.is_some_and(|u| st > u) {
                break;
            }
            if ex.contains(&st) || overridden.contains(&(e.uid.clone(), st)) {
                continue;
            }
            if st + sp > from && st < to {
                out.push(mk(e, st, st + sp));
            }
        }
    }
    out.sort_by_key(|o| o.start);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(s: &str) -> i64 {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap().and_utc().timestamp()
    }

    #[test]
    fn utc_and_folded_lines() {
        let c = parse("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Plan\\, ning\r\n  meeting\r\nDTSTART:20260105T090000Z\r\nDTEND:20260105T100000Z\r\nORGANIZER;CN=\"Ayse Y\":mailto:ayse@x.com\r\nEND:VEVENT\r\nEND:VCALENDAR");
        let o = expand(&c, 0, i64::MAX / 4);
        assert_eq!(o.len(), 1);
        assert_eq!(o[0].title, "Plan, ning meeting");
        assert_eq!(o[0].start, ts("2026-01-05 09:00"));
        assert_eq!(o[0].organizer.as_deref(), Some("Ayse Y"));
    }

    #[test]
    fn windows_tzid_and_floating_duration() {
        // Berlin is UTC+1 in January, +2 in July.
        let c = parse("BEGIN:VEVENT\nUID:b\nDTSTART;TZID=W. Europe Standard Time:20260105T090000\nDURATION:PT1H30M\nEND:VEVENT\nBEGIN:VEVENT\nUID:c\nDTSTART;TZID=Turkey Standard Time:20260705T090000\nDTEND;TZID=Europe/Istanbul:20260705T100000\nEND:VEVENT");
        let o = expand(&c, 0, i64::MAX / 4);
        assert_eq!(o[0].start, ts("2026-01-05 08:00"));
        assert_eq!(o[0].end - o[0].start, 5400);
        assert_eq!(o[1].start, ts("2026-07-05 06:00")); // Istanbul is UTC+3 all year
    }

    #[test]
    fn weekly_byday_exdate_override_until() {
        let c = parse(
            "BEGIN:VEVENT\nUID:r\nSUMMARY:Standup\nDTSTART;TZID=Europe/Berlin:20260105T090000\nDTEND;TZID=Europe/Berlin:20260105T093000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=20260121T000000Z\nEXDATE;TZID=Europe/Berlin:20260107T090000\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:r\nSUMMARY:Moved\nRECURRENCE-ID;TZID=Europe/Berlin:20260112T090000\nDTSTART;TZID=Europe/Berlin:20260112T140000\nDTEND;TZID=Europe/Berlin:20260112T143000\nEND:VEVENT",
        );
        let o = expand(&c, ts("2026-01-01 00:00"), ts("2026-03-01 00:00"));
        let starts: Vec<i64> = o.iter().map(|x| x.start).collect();
        // Mon 5, (Wed 7 excluded), Mon 12 moved to 14:00 local, Wed 14, Mon 19, Wed 21 is past UNTIL.
        assert_eq!(starts, vec![ts("2026-01-05 08:00"), ts("2026-01-12 13:00"), ts("2026-01-14 08:00"), ts("2026-01-19 08:00")]);
        assert_eq!(o[1].title, "Moved");
    }

    #[test]
    fn count_monthly_ordinal_and_allday_and_cancelled() {
        let c = parse("BEGIN:VEVENT\nUID:m\nSUMMARY:Board\nDTSTART:20260101T100000Z\nDTEND:20260101T110000Z\nRRULE:FREQ=MONTHLY;BYDAY=2TU;COUNT=3\nEND:VEVENT\nBEGIN:VEVENT\nUID:d\nSUMMARY:Holiday\nDTSTART;VALUE=DATE:20260501\nEND:VEVENT\nBEGIN:VEVENT\nUID:x\nSTATUS:CANCELLED\nDTSTART:20260102T100000Z\nDTEND:20260102T110000Z\nEND:VEVENT");
        let o = expand(&c, 0, ts("2027-01-01 00:00"));
        // Second Tuesday: Jan 13? DTSTART itself (Jan 1) is before the first 2TU and is not generated by BYDAY.
        let board: Vec<i64> = o.iter().filter(|x| x.uid == "m").map(|x| x.start).collect();
        assert_eq!(board, vec![ts("2026-01-13 10:00"), ts("2026-02-10 10:00"), ts("2026-03-10 10:00")]);
        let h = o.iter().find(|x| x.uid == "d").unwrap();
        assert_eq!(h.end - h.start, 86400);
        assert!(o.iter().all(|x| x.uid != "x"));
    }

    #[test]
    fn hostile_rules_do_not_panic() {
        // Release builds abort on panic: one bad feed or invitation must not take the server down.
        for rule in ["FREQ=WEEKLY;BYDAY=ÇA", "FREQ=DAILY;INTERVAL=1000000000000000", "FREQ=WEEKLY;INTERVAL=9223372036854775807", "FREQ=MONTHLY;BYDAY=-2147483648MO"] {
            let c = parse(&format!("BEGIN:VEVENT\nUID:h\nDTSTART:20260105T090000Z\nDURATION:P99999999999999999W\nDTEND:20260105T100000Z\nRRULE:{rule}\nEND:VEVENT"));
            let _ = expand(&c, ts("2026-01-01 00:00"), ts("2026-03-01 00:00"));
        }
        let c = parse("BEGIN:VEVENT\nUID:e\nDTSTART:+2621431231T090000Z\nDTEND:+2621431231T100000Z\nRRULE:FREQ=DAILY;UNTIL=+2621431231\nEND:VEVENT");
        let _ = expand(&c, 0, i64::MAX / 4);
    }

    #[test]
    fn daily_interval_count() {
        let c = parse("BEGIN:VEVENT\nUID:i\nDTSTART:20260105T090000Z\nDTEND:20260105T093000Z\nRRULE:FREQ=DAILY;INTERVAL=2;COUNT=3\nEND:VEVENT");
        let o = expand(&c, 0, ts("2027-01-01 00:00"));
        assert_eq!(o.iter().map(|x| x.start).collect::<Vec<_>>(), vec![ts("2026-01-05 09:00"), ts("2026-01-07 09:00"), ts("2026-01-09 09:00")]);
    }
}
