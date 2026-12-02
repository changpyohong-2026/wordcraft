//! Interface localisation (English, Korean). Strings in code stay English and are the lookup
//! keys; a per-language catalog (`ko.tsv`) maps them to display text when they are drawn. Command
//! ids, `UiState` values (the ribbon tab, Backstage page), the control channel, the CLI and MCP
//! never see translated text. A string without a translation is shown in English.
//!
//! A trimmed port of VectorCraft's `crates/ui-egui/src/i18n` (commit e22d22a4).
//!
//! - [`t`]: a plain string in the language the UI is drawn in.
//! - [`t_id`]: a command label, keyed by command id first (`@id` rows), then by its English text.
//! - [`fmt`]: fill `{name}` placeholders after [`t`].
//! - [`msg`]: a status message (`@msg` rows; templates such as `Exported {path}`).

mod catalog;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use catalog::Catalog;

/// One supported UI language.
pub struct LangInfo {
    /// BCP 47 code, lowercase; also the `language` preference value.
    pub code: &'static str,
    /// The language's name in itself (the Options dropdown).
    pub name: &'static str,
    /// Catalog file contents (empty for the built-in English).
    source: &'static str,
    catalog: OnceLock<Catalog>,
}

/// English first: it is the fallback and the source language.
pub static LANGUAGES: [LangInfo; 2] = [
    LangInfo { code: "en", name: "English", source: "", catalog: OnceLock::new() },
    LangInfo { code: "ko", name: "한국어", source: include_str!("ko.tsv"), catalog: OnceLock::new() },
];

impl LangInfo {
    fn catalog(&self) -> &Catalog {
        self.catalog.get_or_init(|| Catalog::parse(self.source))
    }
}

/// A language the UI can be shown in (a handle into [`LANGUAGES`]).
#[derive(Clone, Copy)]
pub struct Lang(&'static LangInfo);

impl std::fmt::Debug for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lang({})", self.0.code)
    }
}

impl PartialEq for Lang {
    fn eq(&self, other: &Self) -> bool {
        self.0.code == other.0.code
    }
}

impl Eq for Lang {}

impl Lang {
    pub const EN: Lang = Lang(&LANGUAGES[0]);

    pub fn code(self) -> &'static str {
        self.0.code
    }

    pub fn name(self) -> &'static str {
        self.0.name
    }

    /// A language by its exact code.
    pub fn from_code(code: &str) -> Option<Lang> {
        LANGUAGES.iter().find(|l| l.code.eq_ignore_ascii_case(code)).map(Lang)
    }

    /// Resolve the `language` preference: a language code, or `auto` (and anything unknown) to
    /// follow the system locale.
    pub fn from_pref(pref: &str) -> Lang {
        Lang::from_code(pref).unwrap_or_else(system_lang)
    }

    pub fn all() -> impl Iterator<Item = Lang> {
        LANGUAGES.iter().map(Lang)
    }

    fn catalog(self) -> &'static Catalog {
        self.0.catalog()
    }
}

/// The registered language for a locale tag such as `ko_KR.UTF-8`, `ko-KR`, `en_US`; `None` if
/// it isn't supported. `C`/`POSIX` mean English.
pub fn lang_from_tag(tag: &str) -> Option<Lang> {
    let base = tag.split(['.', '@']).next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
    let primary = base.split('-').next().unwrap_or("");
    if primary == "c" || primary == "posix" {
        return Some(Lang::EN);
    }
    Lang::from_code(primary)
}

static SYSTEM: OnceLock<Lang> = OnceLock::new();

/// The system language (cached): `WORDCRAFT_LOCALE`, then `LC_ALL`, `LC_MESSAGES`, `LANG`,
/// `LANGUAGE`; English when none names a supported language.
pub fn system_lang() -> Lang {
    *SYSTEM.get_or_init(|| {
        if cfg!(target_arch = "wasm32") {
            return Lang::EN;
        }
        for var in ["WORDCRAFT_LOCALE", "LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
            let Some(v) = std::env::var(var).ok().filter(|v| !v.is_empty()) else { continue };
            if let Some(l) = v.split(':').find_map(lang_from_tag) {
                return l;
            }
        }
        Lang::EN
    })
}

/// Index into [`LANGUAGES`] of the language the UI is drawn in.
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Set the UI language for drawing (the app calls this once per frame from the preference).
pub fn set_current(lang: Lang) {
    let i = LANGUAGES.iter().position(|l| l.code == lang.code()).unwrap_or(0);
    CURRENT.store(i, Ordering::Relaxed);
}

/// The language the UI is drawn in.
pub fn current() -> Lang {
    Lang(LANGUAGES.get(CURRENT.load(Ordering::Relaxed)).unwrap_or(&LANGUAGES[0]))
}

/// Translate an English UI string into the current language.
pub fn t(s: &str) -> &str {
    tr(current(), s)
}

/// Translate an English UI string; unknown strings come back unchanged.
pub fn tr(lang: Lang, s: &str) -> &str {
    let hit = lang.catalog().plain(s);
    record(lang, s, hit.is_some());
    hit.unwrap_or(s)
}

/// Like [`t`], for an English word that needs a different translation in one place (`context`
/// column of the catalog): `Open` in the paragraph-spacing list is not `Open` a file.
pub fn t_ctx<'a>(context: &str, s: &'a str) -> &'a str {
    let lang = current();
    match lang.catalog().contextual(context, s) {
        Some(tr) => {
            record(lang, s, true);
            tr
        }
        None => tr(lang, s),
    }
}

/// A command label: the `@id` row for `id`, else the translation of the English `label`.
pub fn t_id<'a>(id: &str, label: &'a str) -> &'a str {
    let lang = current();
    match lang.catalog().id(id) {
        Some(s) => {
            record(lang, label, true);
            s
        }
        None => tr(lang, label),
    }
}

/// A command's ribbon location such as `Home › Font`, each part translated.
pub fn location(loc: &str) -> String {
    if loc.contains(" › ") { loc.split(" › ").map(t).collect::<Vec<_>>().join(" › ") } else { t(loc).to_string() }
}

/// Fill `{name}` placeholders. Unknown placeholders are left as written.
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (k, v) in args {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Translate a status or error message (`@msg` rows) for display; unknown ones stay as they are.
pub fn msg(s: &str) -> String {
    let lang = current();
    let Some((template, caps)) = lang.catalog().message(s) else {
        // Plain rows also serve short messages.
        return tr(lang, s).to_string();
    };
    record(lang, s, true);
    let values: Vec<(&str, String)> = caps.into_iter().map(|(k, v)| (k, tr(lang, v).to_string())).collect();
    let args: Vec<(&str, &str)> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
    fmt(template, &args)
}

/// Lookup recording, for coverage reports (`WORDCRAFT_I18N_REPORT`, the tests, the screenshot
/// example): every distinct key looked up in a non-English language, and the ones without a
/// translation. Off unless [`start_recording`] was called.
static RECORDING: AtomicBool = AtomicBool::new(false);
static SEEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
static MISSED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn record(lang: Lang, s: &str, hit: bool) {
    // Text without Latin letters (numbers, symbols, an already translated string) isn't a key.
    if !RECORDING.load(Ordering::Relaxed) || lang == Lang::EN || !s.chars().any(|c| c.is_ascii_alphabetic()) {
        return;
    }
    SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(s.to_string());
    if !hit {
        MISSED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(s.to_string());
    }
}

/// Start recording lookups (see [`report`]).
pub fn start_recording() {
    RECORDING.store(true, Ordering::Relaxed);
}

/// (distinct keys looked up, distinct keys without a translation) since [`start_recording`].
pub fn report() -> (Vec<String>, Vec<String>) {
    let seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().cloned().collect();
    let missed = MISSED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().cloned().collect();
    (seen, missed)
}

/// Does `lang` translate this plain string?
pub fn has(lang: Lang, s: &str) -> bool {
    lang.catalog().plain(s).is_some()
}

/// Malformed lines in a language's catalog (the tests insist there are none).
pub fn catalog_errors(lang: Lang) -> Vec<String> {
    catalog::parse_entries(lang.0.source).1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_map_to_languages() {
        assert_eq!(lang_from_tag("ko_KR.UTF-8"), Lang::from_code("ko"));
        assert_eq!(lang_from_tag("ko"), Lang::from_code("ko"));
        assert_eq!(lang_from_tag("en_US.UTF-8"), Some(Lang::EN));
        assert_eq!(lang_from_tag("C"), Some(Lang::EN));
        assert_eq!(lang_from_tag("de_DE"), None);
        assert_eq!(Lang::from_pref("en"), Lang::EN);
    }

    #[test]
    fn korean_catalog_parses_and_translates() {
        let ko = Lang::from_code("ko").expect("ko registered");
        assert!(catalog_errors(ko).is_empty(), "{:?}", catalog_errors(ko));
        assert_eq!(tr(ko, "Home"), "홈");
        assert_eq!(tr(ko, "Insert"), "삽입");
        assert_eq!(tr(Lang::EN, "Home"), "Home");
        assert_eq!(tr(ko, "No such string here"), "No such string here");
        // A word with two meanings: the context row wins where it is asked for.
        assert_eq!(tr(ko, "Open"), "열기");
        assert_eq!(ko.catalog().contextual("paragraph spacing", "Open"), Some("넓게"));
    }

    #[test]
    fn placeholders_survive_translation() {
        let ko = Lang::from_code("ko").expect("ko registered");
        for (ctx, src, tr) in catalog::parse_entries(ko.0.source).0 {
            if ctx == "@plural" {
                continue;
            }
            let mut a = catalog::placeholders(&src);
            let mut b = catalog::placeholders(&tr);
            a.sort_unstable();
            b.sort_unstable();
            assert_eq!(a, b, "placeholders differ: {src} → {tr}");
        }
    }
}
