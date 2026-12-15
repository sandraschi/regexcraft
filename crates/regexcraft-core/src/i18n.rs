//! RegexCraft interface translations powered by upstream `craft-i18n`
//! (`storytold/craft-libs`, rev `249a41bd9306a1b34330ac94e596a1a8b881378a`).
//!
//! Catalogs live in `<repo>/i18n/<locale>.tsv` using stable `@id` keys and are
//! compiled directly into the binary via `include_str!` (zero runtime file reads).

use std::sync::LazyLock;

/// Offered interface locales whose Latin scripts render cleanly with egui's
/// bundled fonts. Pseudo-locales (`en-XA`, `ar-XB`) are embedded for testing
/// and conformance gates but not shown in the user picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Lang {
    #[default]
    En,
    De,
    Fr,
    Es,
}

impl Lang {
    pub const OFFERED: [Self; 4] = [Self::En, Self::De, Self::Fr, Self::Es];

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
            Self::Fr => "fr",
            Self::Es => "es",
        }
    }

    pub fn display_name(self) -> &'static str {
        tid(
            self,
            "language.name",
            match self {
                Self::En => "English",
                Self::De => "Deutsch",
                Self::Fr => "Français",
                Self::Es => "Español",
            },
        )
    }

    /// Parse a saved locale tag or OS locale string; falls back to English.
    pub fn from_code(code: &str) -> Self {
        let base = code
            .trim()
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match base.as_str() {
            "de" => Self::De,
            "fr" => Self::Fr,
            "es" => Self::Es,
            _ => Self::En,
        }
    }

    fn to_craft(self) -> craft_i18n::Lang {
        ENGINE
            .from_code(self.code())
            .unwrap_or(craft_i18n::Lang::EN)
    }
}

static EMBEDDED: &craft_i18n::Embedded = &[
    ("de", "", include_str!("../../../i18n/de.tsv")),
    ("fr", "", include_str!("../../../i18n/fr.tsv")),
    ("es", "", include_str!("../../../i18n/es.tsv")),
    ("en-XA", "", include_str!("../../../i18n/en-XA.tsv")),
    ("ar-XB", "", include_str!("../../../i18n/ar-XB.tsv")),
];

static OFFERED_CODES: &[&str] = &["de", "fr", "es"];

static ENGINE: LazyLock<craft_i18n::I18n> = LazyLock::new(|| {
    let (i18n, problems) = craft_i18n::I18n::new(EMBEDDED, OFFERED_CODES);
    for p in &problems {
        eprintln!("translation catalog: {p}");
    }
    i18n
});

/// Warm the catalog engine at startup so the first frame does not pay parsing cost.
pub fn init() {
    LazyLock::force(&ENGINE);
}

/// Look up a stable `@id` key for `lang`, falling back to English / `fallback`.
/// Never fails or panics.
pub fn tid(lang: Lang, id: &str, fallback: &'static str) -> &'static str {
    ENGINE.tid(lang.to_craft(), id, fallback)
}

/// Format `{name}` placeholders with bidi isolation via `craft_i18n::fmt`.
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    craft_i18n::fmt(template, args)
}

/// CLDR plural lookup for `n`.
pub fn trn(lang: Lang, one: &str, other: &str, n: usize) -> String {
    ENGINE.trn(lang.to_craft(), n as u64, one, other)
}

/// Detect the operating system's preferred locale, falling back to English.
pub fn system_lang() -> Lang {
    Lang::from_code(ENGINE.code(ENGINE.system_lang()))
}

/// Check all embedded catalogs for structural or placeholder issues.
pub fn check_all() -> Vec<String> {
    ENGINE.check_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalogs_parse_without_problems() {
        let problems = check_all();
        assert!(problems.is_empty(), "catalog problems: {problems:?}");
    }

    #[test]
    fn offered_locales_translate_and_german_uses_real_umlauts() {
        assert_eq!(tid(Lang::En, "menu.file", "File"), "File");
        assert_eq!(tid(Lang::De, "menu.file", "File"), "Datei");
        assert_eq!(tid(Lang::Fr, "menu.file", "File"), "Fichier");
        assert_eq!(tid(Lang::Es, "menu.file", "File"), "Archivo");
        // Verify real German umlauts (no ASCII ae/oe/ue transliteration)
        assert_eq!(
            tid(Lang::De, "sidebar.studio.explain", "Explain & Highlight"),
            "Erklären & Markieren"
        );
        assert_eq!(tid(Lang::De, "studio.valid", "VALID"), "GÜLTIG");
        assert_eq!(tid(Lang::De, "menu.help.about", "About"), "Über RegexCraft");
    }

    #[test]
    fn fmt_and_plurals_work() {
        let tmpl = tid(
            Lang::De,
            "chat.context_meter",
            "Context ~{used} / {budget} tok",
        );
        let rendered = fmt(tmpl, &[("used", "420"), ("budget", "8192")]);
        assert!(rendered.contains("420"));
        assert!(rendered.contains("8192"));
        assert_eq!(trn(Lang::En, "{n} match", "{n} matches", 1), "1 match");
        assert_eq!(trn(Lang::En, "{n} match", "{n} matches", 5), "5 matches");
    }
}
