// SPDX-License-Identifier: AGPL-3.0-or-later
//! Complete 12-language i18n for the desktop client (100% key coverage across all
//! 12 languages, including Georgian `ka` and Arabic `ar`).

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    #[default]
    En,
    Zh,
    Ka,
    Ru,
    Es,
    Fr,
    De,
    Ja,
    Ko,
    Pt,
    Ar,
    Tr,
}

impl Lang {
    pub const ALL: [Lang; 12] = [
        Lang::En,
        Lang::Zh,
        Lang::Ka,
        Lang::Ru,
        Lang::Es,
        Lang::Fr,
        Lang::De,
        Lang::Ja,
        Lang::Ko,
        Lang::Pt,
        Lang::Ar,
        Lang::Tr,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Zh => "zh",
            Lang::Ka => "ka",
            Lang::Ru => "ru",
            Lang::Es => "es",
            Lang::Fr => "fr",
            Lang::De => "de",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::Pt => "pt",
            Lang::Ar => "ar",
            Lang::Tr => "tr",
        }
    }

    pub fn from_code(raw: &str) -> Option<Lang> {
        let code = raw.trim().to_ascii_lowercase();
        if code.starts_with("zh") {
            Some(Lang::Zh)
        } else if code.starts_with("ka") {
            Some(Lang::Ka)
        } else if code.starts_with("ru") {
            Some(Lang::Ru)
        } else if code.starts_with("es") {
            Some(Lang::Es)
        } else if code.starts_with("fr") {
            Some(Lang::Fr)
        } else if code.starts_with("de") {
            Some(Lang::De)
        } else if code.starts_with("ja") {
            Some(Lang::Ja)
        } else if code.starts_with("ko") {
            Some(Lang::Ko)
        } else if code.starts_with("pt") {
            Some(Lang::Pt)
        } else if code.starts_with("ar") {
            Some(Lang::Ar)
        } else if code.starts_with("tr") {
            Some(Lang::Tr)
        } else if code.starts_with("en") {
            Some(Lang::En)
        } else {
            None
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Zh => "简体中文",
            Lang::Ka => "ქართული",
            Lang::Ru => "Русский",
            Lang::Es => "Español",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
            Lang::Ja => "日本語",
            Lang::Ko => "한국어",
            Lang::Pt => "Português",
            // Prefix with Unicode LRM (\u{200E}) so iced 0.13's pick_list keeps
            // the label left-anchored inside the menu box while HarfBuzz still
            // shapes the Arabic script RTL with full ligatures.
            Lang::Ar => "\u{200E}العربية",
            Lang::Tr => "Türkçe",
        }
    }
}

impl std::fmt::Display for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

type Catalog = HashMap<String, HashMap<String, String>>;

fn catalog() -> &'static Catalog {
    static CAT: OnceLock<Catalog> = OnceLock::new();
    CAT.get_or_init(|| {
        serde_json::from_str(include_str!("i18n_data.json"))
            .expect("embedded i18n_data.json must be valid JSON")
    })
}

pub fn t(lang: Lang, key: &str) -> String {
    let cat = catalog();
    let val = cat
        .get(lang.code())
        .and_then(|m| m.get(key))
        .or_else(|| cat.get("en").and_then(|m| m.get(key)))
        .map(String::as_str)
        .unwrap_or(key);
    if lang == Lang::Ar {
        // Anchor Arabic paragraphs LTR in iced 0.13 Shrink widgets (buttons,
        // pick_list, checkboxes) while preserving HarfBuzz RTL ligatures.
        format!("\u{200E}{val}")
    } else {
        val.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_12_languages_translate_every_key() {
        let cat = catalog();
        let en = cat.get("en").expect("en table");
        assert!(en.len() >= 100, "expected >= 100 keys, got {}", en.len());
        for lang in Lang::ALL {
            let table = cat
                .get(lang.code())
                .unwrap_or_else(|| panic!("missing language table {}", lang.code()));
            for key in en.keys() {
                let v = table
                    .get(key)
                    .unwrap_or_else(|| panic!("missing key '{key}' in language '{}'", lang.code()));
                assert!(!v.trim().is_empty(), "empty value for '{key}' in '{}'", lang.code());
            }
        }
    }
}
