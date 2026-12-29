use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char},
    sync::OnceLock,
};

pub const LANGUAGES: [&str; 9] = ["zh-CN", "en", "ja", "ko", "fr", "de", "es", "pt-BR", "it"];
const PLAYER: &str = include_str!("../ui/player.json");
const SOURCES: [&str; 4] = [
    include_str!("../ui/home.json"),
    include_str!("../ui/guide.json"),
    include_str!("../ui/native.json"),
    PLAYER,
];

pub fn translations(language: &str, player: bool) -> HashMap<String, String> {
    let mut words = HashMap::new();
    let Some(index) = LANGUAGES[1..].iter().position(|&s| s == language) else {
        return words;
    };
    for source in if player { &[PLAYER][..] } else { &SOURCES[..] } {
        let table: HashMap<String, [String; 8]> =
            serde_json::from_str(source).expect("translation table");
        for (key, mut variants) in table {
            words.insert(key, std::mem::take(&mut variants[index]));
        }
    }
    words
}

static TITLES: OnceLock<HashMap<String, CString>> = OnceLock::new();

pub fn init_player(language: &str) {
    TITLES.get_or_init(|| {
        translations(language, true)
            .into_iter()
            .map(|(k, v)| (k, CString::new(v).expect("translation has no NUL")))
            .collect()
    });
}

// The C caller supplies a literal. Both the fallback and the translated string live for the process.
#[unsafe(no_mangle)]
unsafe extern "C" fn yao_text(zh: *const c_char) -> *const c_char {
    let key = unsafe { CStr::from_ptr(zh) }.to_str().unwrap_or_default();
    TITLES
        .get()
        .and_then(|map| map.get(key))
        .map_or(zh, |s| s.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_locale_has_all_labels_and_placeholders() {
        for locale in &LANGUAGES[1..] {
            let words = translations(locale, false);
            assert!(words.len() >= 100);
            for (key, value) in &words {
                assert!(
                    !value.trim().is_empty() && !value.contains('\0'),
                    "{locale} {key}"
                );
                for placeholder in ["{name}", "{n}", "@VERSION@"] {
                    assert_eq!(
                        key.contains(placeholder),
                        value.contains(placeholder),
                        "{locale} {key}"
                    );
                }
            }
        }
    }
}
