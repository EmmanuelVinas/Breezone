//! What is new in each version (« Quoi de neuf »), shown once to each user after an update.
//!
//! The news live in `news/news.json`, compiled in: a few points per version, written for people
//! (not the changelog). A user's `news_seen` is the last version whose news they saw; they are shown
//! the versions after it, up to the one running.

use crate::i18n::Lang;
use crate::update::Version;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

const NEWS: &str = include_str!("../news/news.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Words {
    pub fr: String,
    pub en: String,
    pub es: String,
}

impl Words {
    fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::Fr => &self.fr,
            Lang::En => &self.en,
            Lang::Es => &self.es,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Item {
    /// A name the clients draw ("palette", "energy"…); an unknown one gets a generic icon.
    pub icon: String,
    /// The screen « Voir » opens ("energy", "routines", "account"…), if any.
    pub target: Option<String>,
    pub title: Words,
    pub text: Words,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    /// `x.y.z` or `x.y.z-beta.n`: the first version that has these news.
    pub version: String,
    pub items: Vec<Item>,
}

/// Every release with news, newest first.
pub fn all() -> &'static [Release] {
    static ALL: OnceLock<Vec<Release>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut list: Vec<Release> = serde_json::from_str(NEWS).expect("news/news.json is valid");
        list.sort_by_key(|r| std::cmp::Reverse(Version::parse(&r.version)));
        list
    })
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ItemView {
    pub icon: String,
    pub target: Option<String>,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ReleaseView {
    pub version: String,
    pub items: Vec<ItemView>,
}

/// The news of the versions after `seen` up to `current`, newest first, in `lang`. Without `seen`,
/// every version up to `current` (to read them again). A release newer than the one running
/// (written ahead) is not shown yet.
pub fn between(releases: &[Release], seen: Option<&Version>, current: &Version, lang: Lang) -> Vec<ReleaseView> {
    releases
        .iter()
        .filter(|r| Version::parse(&r.version).is_some_and(|v| &v <= current && seen.is_none_or(|s| &v > s)))
        .map(|r| ReleaseView {
            version: r.version.clone(),
            items: r
                .items
                .iter()
                .map(|i| ItemView { icon: i.icon.clone(), target: i.target.clone(), title: i.title.get(lang).to_string(), text: i.text.get(lang).to_string() })
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str) -> Release {
        let words = Words { fr: format!("fr {version}"), en: format!("en {version}"), es: format!("es {version}") };
        Release { version: version.into(), items: vec![Item { icon: "palette".into(), target: None, title: words.clone(), text: words }] }
    }

    fn versions(list: &[ReleaseView]) -> Vec<&str> {
        list.iter().map(|r| r.version.as_str()).collect()
    }

    #[test]
    fn the_file_reads_and_every_version_parses() {
        assert!(!all().is_empty());
        for r in all() {
            assert!(Version::parse(&r.version).is_some(), "{} is not a version", r.version);
            assert!(!r.items.is_empty(), "{} has no news", r.version);
            for i in &r.items {
                for lang in Lang::ALL {
                    assert!(!i.title.get(lang).trim().is_empty() && !i.text.get(lang).trim().is_empty(), "{}: a text is missing", r.version);
                }
            }
        }
    }

    #[test]
    fn shows_the_versions_after_the_one_seen_up_to_the_one_running() {
        let list = vec![release("0.18.0"), release("0.17.2-beta.3"), release("0.17.1"), release("0.17.0")];
        let v = |s: &str| Version::parse(s).unwrap();
        // A stable user updating from 0.17.0 to 0.17.2: the beta's news come with the release.
        assert_eq!(versions(&between(&list, Some(&v("0.17.0")), &v("0.17.2"), Lang::Fr)), ["0.17.2-beta.3", "0.17.1"]);
        // A beta user sees them at the beta that brought them, and not again.
        assert_eq!(versions(&between(&list, Some(&v("0.17.1")), &v("0.17.2-beta.3"), Lang::Fr)), ["0.17.2-beta.3"]);
        assert!(between(&list, Some(&v("0.17.2-beta.3")), &v("0.17.2"), Lang::Fr).is_empty());
        // News written ahead wait for their version.
        assert!(between(&list, Some(&v("0.17.2")), &v("0.17.2"), Lang::Fr).is_empty());
        // Everything up to now, to read them again.
        assert_eq!(versions(&between(&list, None, &v("0.17.2"), Lang::Fr)), ["0.17.2-beta.3", "0.17.1", "0.17.0"]);
        assert_eq!(between(&list, None, &v("0.17.0"), Lang::Es)[0].items[0].title, "es 0.17.0");
    }
}
