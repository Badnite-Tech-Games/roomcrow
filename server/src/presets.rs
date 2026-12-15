//! Allowlists for meeting notices, classifications and wayfinding. Mirrored by web-ui/src/presets.ts.
use crate::api::{bad, R};

/// Notices; `catering` and `break` take a `@HH:MM` suffix (e.g. `catering@12:30`).
pub const NOTICES: &[&str] = &[
    "wifi", "catering", "break", "no_phone", "no_recording", "no_photo", "silence", "do_not_disturb", "door_closed",
    "video_call", "interpreter", "hybrid", "private", "nda", "security_check", "no_laptop", "clean_desk", "cleaning",
    "setup", "no_food", "no_entry_late", "badge", "visitors", "livestream", "whiteboard_clear", "sanitize",
    "device_check", "vip", "overflow",
];
const TIMED: &[&str] = &["catering", "break", "cleaning", "setup"];

pub const CLASSIFICATIONS: &[&str] = &[
    "tr_tasnif_disi", "tr_hizmete_ozel", "tr_ozel", "tr_gizli", "tr_cok_gizli",
    "unclassified", "official", "restricted", "confidential", "secret", "top_secret",
    "nato_unclassified", "nato_restricted", "nato_confidential", "nato_secret", "cosmic_top_secret",
    "internal", "company_confidential", "strictly_confidential",
];

pub const WAY_KINDS: &[&str] =
    &["entry", "exit", "emergency", "restroom", "elevator", "stairs", "reception", "cafeteria", "prayer", "parking", "wifi_zone"];
pub const WAY_DIRS: &[&str] = &["left", "right", "up", "down", "straight"];

/// Custom notice / sign keys made in the panel: `x_` + 1-24 of [a-z0-9]. A key whose definition was deleted
/// later simply stops showing on the door.
fn custom_key(k: &str) -> bool {
    k.strip_prefix("x_").is_some_and(|r| (1..=24).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct CustomDef {
    pub key: String,
    pub icon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<String>,
    #[serde(default)]
    pub tr: String,
    #[serde(default)]
    pub en: String,
}

/// Validates the custom notice (`tones`) or sign catalogue; returns JSON text, None when empty.
pub fn custom_defs(list: &[CustomDef], tones: bool) -> R<Option<String>> {
    if list.len() > 30 {
        return Err(bad("en fazla 30 özel kayıt"));
    }
    let mut seen = vec![];
    let mut clean = vec![];
    for d in list {
        let (tr, en) = (d.tr.trim(), d.en.trim());
        let text_ok = |s: &str| s.chars().count() <= 60 && !s.chars().any(char::is_control);
        let icon_ok = (1..=40).contains(&d.icon.len()) && d.icon.bytes().all(|b| b.is_ascii_alphanumeric());
        let tone_ok = match (&d.tone, tones) {
            (None, _) => true,
            (Some(t), true) => ["info", "ok", "warn", "danger", "neutral"].contains(&t.as_str()),
            (Some(_), false) => false,
        };
        if !custom_key(&d.key) || seen.contains(&d.key.as_str()) || !icon_ok || !tone_ok || (tr.is_empty() && en.is_empty()) || !text_ok(tr) || !text_ok(en) {
            return Err(bad("geçersiz özel kayıt"));
        }
        seen.push(d.key.as_str());
        clean.push(CustomDef { key: d.key.clone(), icon: d.icon.clone(), tone: d.tone.clone(), tr: tr.into(), en: en.into() });
    }
    Ok((!clean.is_empty()).then(|| serde_json::to_string(&clean).unwrap_or_default()))
}

fn time_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5 && b[2] == b':' && s[..2].parse::<u8>().is_ok_and(|h| h < 24) && s[3..].parse::<u8>().is_ok_and(|m| m < 60)
}

/// Validates a list of notice keys (max 10, no duplicates); returns JSON text, None when empty.
pub fn notices(list: &[String]) -> R<Option<String>> {
    if list.len() > 10 {
        return Err(bad("en fazla 10 duyuru"));
    }
    let mut seen = vec![];
    for k in list {
        let (base, param) = match k.split_once('@') {
            Some((b, p)) => (b, Some(p)),
            None => (k.as_str(), None),
        };
        if !(NOTICES.contains(&base) || custom_key(base)) || param.is_some_and(|p| !TIMED.contains(&base) || !time_ok(p)) || seen.contains(&base) {
            return Err(bad("geçersiz duyuru"));
        }
        seen.push(base);
    }
    Ok((!list.is_empty()).then(|| serde_json::to_string(list).unwrap_or_default()))
}

pub fn classification(k: &str) -> R<Option<String>> {
    match k.trim() {
        "" => Ok(None),
        k if CLASSIFICATIONS.contains(&k) => Ok(Some(k.to_string())),
        _ => Err(bad("geçersiz gizlilik derecesi")),
    }
}

pub fn speakers(list: &[String]) -> R<Option<String>> {
    if list.len() > 8 {
        return Err(bad("en fazla 8 konuşmacı"));
    }
    let mut clean = vec![];
    for s in list.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if s.chars().count() > 60 {
            return Err(bad("konuşmacı adı en fazla 60 karakter"));
        }
        clean.push(s);
    }
    Ok((!clean.is_empty()).then(|| serde_json::to_string(&clean).unwrap_or_default()))
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct TimelineItem {
    pub t: String,
    pub title: String,
}

pub fn timeline(list: &[TimelineItem]) -> R<Option<String>> {
    if list.len() > 12 {
        return Err(bad("en fazla 12 program satırı"));
    }
    let mut clean = vec![];
    for i in list.iter().filter(|i| !i.title.trim().is_empty()) {
        let title = i.title.trim();
        if !time_ok(&i.t) || title.chars().count() > 80 {
            return Err(bad("geçersiz program satırı"));
        }
        clean.push(TimelineItem { t: i.t.clone(), title: title.to_string() });
    }
    Ok((!clean.is_empty()).then(|| serde_json::to_string(&clean).unwrap_or_default()))
}

/// Kind of a non-talk flow item: a built-in notice or a custom one.
pub fn flow_kind(k: &str) -> R<String> {
    if NOTICES.contains(&k) || custom_key(k) { Ok(k.to_string()) } else { Err(bad("geçersiz akış türü")) }
}

/// Minutes from `from` to `to` (HH:MM); an earlier `to` means past midnight.
pub fn span(from: &str, to: &str) -> R<i64> {
    if !time_ok(from) || !time_ok(to) {
        return Err(bad("saat SS:DD olmalı"));
    }
    let m = |s: &str| s[..2].parse::<i64>().unwrap_or(0) * 60 + s[3..].parse::<i64>().unwrap_or(0);
    Ok((m(to) - m(from)).rem_euclid(1440))
}

/// Id of an extra guest network: 1-12 of [a-z0-9]; "" = default network.
pub fn wifi_id(s: &str) -> R<Option<String>> {
    match s.trim() {
        "" => Ok(None),
        s if s.len() <= 12 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) => Ok(Some(s.to_string())),
        _ => Err(bad("geçersiz Wi-Fi ağı")),
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct WifiNet {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub ssid: String,
    #[serde(default)]
    pub password: String,
}

/// Extra guest networks (max 10, unique ids); JSON text, None when empty.
pub fn wifi_nets(list: &[WifiNet]) -> R<Option<String>> {
    if list.len() > 10 {
        return Err(bad("en fazla 10 Wi-Fi ağı"));
    }
    let ok = |s: &str, max: usize| s.chars().count() <= max && !s.chars().any(char::is_control);
    let mut seen = vec![];
    let mut clean = vec![];
    for w in list {
        let (id, name, ssid) = (w.id.trim(), w.name.trim(), w.ssid.trim());
        if wifi_id(id)?.is_none() || seen.contains(&id) || ssid.is_empty() || !ok(ssid, 32) || !ok(name, 40) || !ok(&w.password, 63) {
            return Err(bad("geçersiz Wi-Fi ağı"));
        }
        seen.push(id);
        clean.push(WifiNet { id: id.into(), name: name.into(), ssid: ssid.into(), password: w.password.clone() });
    }
    Ok((!clean.is_empty()).then(|| serde_json::to_string(&clean).unwrap_or_default()))
}

pub fn note(s: &str) -> R<Option<String>> {
    let s = s.trim();
    if s.chars().count() > 140 {
        return Err(bad("not en fazla 140 karakter"));
    }
    Ok((!s.is_empty()).then(|| s.to_string()))
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Way {
    pub k: String,
    pub a: String,
}

pub fn wayfinding(list: &[Way]) -> R<Option<String>> {
    if list.len() > 6 {
        return Err(bad("en fazla 6 yön işareti"));
    }
    if list.iter().any(|w| !(WAY_KINDS.contains(&w.k.as_str()) || custom_key(&w.k)) || !WAY_DIRS.contains(&w.a.as_str())) {
        return Err(bad("geçersiz yön işareti"));
    }
    Ok((!list.is_empty()).then(|| serde_json::to_string(list).unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notices_validate() {
        assert!(notices(&["wifi".into(), "catering@12:30".into()]).is_ok_and(|v| v.is_some()));
        assert!(notices(&["nope".into()]).is_err());
        assert!(notices(&["wifi@12:30".into()]).is_err());
        assert!(notices(&["break@25:00".into()]).is_err());
        assert!(notices(&["wifi".into(), "wifi".into()]).is_err());
        assert!(notices(&["x_bike1".into()]).is_ok());
        assert!(notices(&["x_Bad".into()]).is_err());
        assert!(notices(&["x_".into()]).is_err());
    }

    #[test]
    fn flow_and_wifi() {
        assert_eq!(span("10:30", "10:45").ok(), Some(15));
        assert_eq!(span("23:50", "00:10").ok(), Some(20));
        assert!(span("10:3", "11:00").is_err());
        assert!(flow_kind("break").is_ok() && flow_kind("x_lunch").is_ok() && flow_kind("bogus").is_err());
        assert!(wifi_id("").is_ok_and(|v| v.is_none()));
        assert!(wifi_id("Guest!").is_err());
        let net = |id: &str, ssid: &str| WifiNet { id: id.into(), name: "".into(), ssid: ssid.into(), password: "x".into() };
        assert!(wifi_nets(&[net("a1", "Guest")]).is_ok_and(|v| v.is_some()));
        assert!(wifi_nets(&[net("a1", "G"), net("a1", "H")]).is_err());
        assert!(wifi_nets(&[net("a1", " ")]).is_err());
    }

    #[test]
    fn custom_validate() {
        let d = |key: &str, tone: Option<&str>| CustomDef { key: key.into(), icon: "Bike".into(), tone: tone.map(String::from), tr: "Bisiklet".into(), en: "".into() };
        assert!(custom_defs(&[d("x_a1", Some("warn"))], true).is_ok_and(|v| v.is_some()));
        assert!(custom_defs(&[d("x_a1", Some("loud"))], true).is_err());
        assert!(custom_defs(&[d("x_a1", Some("warn"))], false).is_err());
        assert!(custom_defs(&[d("x_a1", None), d("x_a1", None)], false).is_err());
        assert!(custom_defs(&[d("wifi", None)], false).is_err());
    }
}
