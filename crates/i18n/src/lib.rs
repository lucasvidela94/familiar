#![allow(
    clippy::missing_errors_doc,
    reason = "the public interface is small and errors are described in docs/architecture.md"
)]

mod en;
mod es;
mod keys;

pub use keys::Key;

use serde::{Deserialize, Serialize};
use std::env;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Es,
}

impl Lang {
    #[must_use]
    pub fn from_tag(tag: &str) -> Self {
        if tag.trim().to_ascii_lowercase().starts_with("es") {
            Self::Es
        } else {
            Self::En
        }
    }

    #[must_use]
    pub fn resolve(configured: Option<&str>) -> Self {
        if let Some(tag) = configured.filter(|value| !value.trim().is_empty()) {
            return Self::from_tag(tag);
        }
        for name in ["FAMILIAR_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Some(raw) = env::var_os(name)
                && let Some(tag) = raw.to_str()
                && !tag.trim().is_empty()
            {
                return Self::from_tag(tag);
            }
        }
        Self::En
    }

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Es => "es",
        }
    }
}

#[must_use]
pub fn tr(lang: Lang, key: Key) -> &'static str {
    match lang {
        Lang::En => en::message(key),
        Lang::Es => es::message(key),
    }
}

#[must_use]
pub fn trf(lang: Lang, key: Key, args: &[(&str, &str)]) -> String {
    let mut rendered = tr(lang, key).to_owned();
    for (name, value) in args {
        rendered = rendered.replace(&format!("{{{name}}}"), value);
    }
    rendered
}

#[cfg(test)]
mod tests {
    use super::{Key, Lang, tr, trf};

    #[test]
    fn resolves_language_tags() {
        assert_eq!(Lang::from_tag("es_AR"), Lang::Es);
        assert_eq!(Lang::from_tag("en_US.UTF-8"), Lang::En);
        assert_eq!(Lang::resolve(Some("es")), Lang::Es);
        assert_eq!(Lang::resolve(Some("en")), Lang::En);
    }

    #[test]
    fn interpolates_named_arguments() {
        let rendered = trf(Lang::Es, Key::PreviewOpenApp, &[("app", "Firefox")]);
        assert_eq!(rendered, "Abrir Firefox");
        let rendered = trf(Lang::En, Key::PreviewDeleteFile, &[("path", "/tmp/x")]);
        assert_eq!(rendered, "Delete /tmp/x (cannot be undone)");
        assert_eq!(tr(Lang::En, Key::HudConfirm), "Confirm");
        assert_eq!(tr(Lang::Es, Key::HudConfirm), "Confirmar");
    }
}
