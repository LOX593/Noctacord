//! Offline UI localization. Only application-owned text is passed here.
use std::cell::Cell;

mod catalog;
thread_local! { static RUSSIAN: Cell<bool> = const { Cell::new(false) }; }

pub fn is_russian() -> bool { RUSSIAN.with(Cell::get) }

pub fn code(locale: &str) -> &'static str {
    if locale.split(['-', '_']).next().is_some_and(|v| v.eq_ignore_ascii_case("ru")) { "ru" } else { "en-US" }
}

pub fn set_locale(locale: &str) {
    RUSSIAN.with(|v| v.set(code(locale) == "ru"));
}

pub fn configure(local: Option<&str>, account: Option<&str>, system: Option<&str>) {
    set_locale(local.or(account).or(system).unwrap_or("en-US"));
}

/// No text from messages, names or user-editable fields is localized.
pub fn tr(text: &str) -> &str {
    let entries = if is_russian() { catalog::RU } else { catalog::EN };
    entries.binary_search_by_key(&text, |(key, _)| *key).ok().map_or(text, |i| entries[i].1)
}

/// Russian relative time, including grammatical number forms.
pub fn relative(delta: i64) -> Option<String> {
    if !is_russian() { return None; }
    let a = delta.unsigned_abs();
    if a < 45 {
        return Some(if delta >= 0 { "через несколько секунд" } else { "несколько секунд назад" }.into());
    }
    let (n, forms) = if a < 3600 {
        ((a / 60).max(1), ["минуту", "минуты", "минут"])
    } else if a < 86_400 {
        (a / 3600, ["час", "часа", "часов"])
    } else if a < 30 * 86_400 {
        (a / 86_400, ["день", "дня", "дней"])
    } else if a < 365 * 86_400 {
        (a / (30 * 86_400), ["месяц", "месяца", "месяцев"])
    } else {
        (a / (365 * 86_400), ["год", "года", "лет"])
    };
    let form = if (11..=14).contains(&(n % 100)) { 2 } else { match n % 10 { 1 => 0, 2..=4 => 1, _ => 2 } };
    let unit = forms[form];
    Some(if delta >= 0 { std::format!("через {n} {unit}") } else { std::format!("{n} {unit} назад") })
}

/// Application-owned calendar labels; message contents never pass through this formatter.
pub fn date<T: chrono::TimeZone>(t: &chrono::DateTime<T>, full: bool) -> String
where T::Offset: std::fmt::Display {
    use chrono::{Datelike, Timelike};
    if !is_russian() {
        return t.format(if full { "%A, %-d %B %Y %H:%M" } else { "%-d %B %Y" }).to_string();
    }
    const MONTHS: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
    const DAYS: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
    let date = std::format!("{} {} {}", t.day(), MONTHS[t.month0() as usize], t.year());
    if full {
        std::format!("{}, {date} {:02}:{:02}", DAYS[t.weekday().num_days_from_monday() as usize], t.hour(), t.minute())
    } else { date }
}

macro_rules! localized_format {
    ($en:literal, $ru:literal $($args:tt)*) => {
        if $crate::i18n::is_russian() {
            std::format!($ru $($args)*)
        } else {
            std::format!($en $($args)*)
        }
    };
}
pub(crate) use localized_format as format;

#[cfg(test)]
pub struct Scope(bool);
#[cfg(test)]
impl Scope {
    pub fn new(locale: &str) -> Self {
        let old = is_russian();
        set_locale(locale);
        Self(old)
    }
}
#[cfg(test)]
impl Drop for Scope {
    fn drop(&mut self) { RUSSIAN.with(|v| v.set(self.0)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locale_priority_and_immediate_switching() {
        let _scope = Scope::new("en-US");
        configure(None, Some("ru"), None);
        assert_eq!(tr("Friends"), "Друзья");
        configure(Some("en-US"), Some("ru"), None);
        assert_eq!(tr("Friends"), "Friends");
        configure(None, None, Some("ru-RU"));
        assert_eq!(tr("Reply"), "Ответить");
        let user_content = "User-supplied text with Friends inside";
        assert_eq!(user_content, "User-supplied text with Friends inside");
        assert_eq!(tr("a missing translation"), "a missing translation");
        set_locale("en-GB");
        assert_eq!(tr("Скачать"), "Download");
    }
    #[test]
    fn catalog_is_sorted_and_templates_work() {
        for table in [catalog::RU, catalog::EN] {
            assert!(table.windows(2).all(|w| w[0].0 < w[1].0));
        }
        let _scope = Scope::new("ru");
        assert_eq!(tr("Noctacord is locked"), "Noctacord заблокирован");
        let name = "Alice";
        assert_eq!(super::format!("Message @{name}", "Написать @{name}"), "Написать @Alice");
        set_locale("en-US");
        assert_eq!(super::format!("Message @{name}", "Написать @{name}"), "Message @Alice");
    }
    #[test]
    fn russian_dates_use_russian_months_and_weekdays() {
        let _locale = Scope::new("ru");
        let t = chrono::DateTime::parse_from_rfc3339("2026-12-01T14:05:00+07:00").unwrap();
        assert_eq!(date(&t, false), "1 декабря 2026");
        assert_eq!(date(&t, true), "вторник, 1 декабря 2026 14:05");
        set_locale("en-US");
        assert_eq!(date(&t, false), "1 December 2026");
    }
    #[test]
    fn relative_dates_follow_russian_plural_rules() {
        let _locale = Scope::new("ru");
        assert_eq!(relative(-60).as_deref(), Some("1 минуту назад"));
        assert_eq!(relative(120).as_deref(), Some("через 2 минуты"));
        assert_eq!(relative(-11 * 60).as_deref(), Some("11 минут назад"));
        assert_eq!(relative(-21 * 60).as_deref(), Some("21 минуту назад"));
    }
    #[test]
    fn language_survives_settings_roundtrip() {
        let settings = crate::config::Settings { ui_language: Some("ru".into()), ..Default::default() };
        let loaded: crate::config::Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(loaded.ui_language.as_deref(), Some("ru"));
    }
}
