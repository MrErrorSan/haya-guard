//! The data behind the page shown in place of a blocked one.
use crate::config::{built_in_reminders, Config, Link};
use crate::rules;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct Category {
    pub id: String,
    /// Only for a site that isn't on our list of useful sites: it copies one that is.
    #[serde(default)]
    pub copy: bool,
    #[serde(rename = "match")]
    words: String,
    pub title: String,
    pub links: Vec<(String, String, String)>,
}

pub fn categories() -> Vec<Category> {
    serde_json::from_str(include_str!("../../alternatives.json").trim_start_matches('\u{feff}'))
        .expect("alternatives.json is valid")
}

/// The category that fits what was being looked for. The last one, `general`, fits everything.
pub fn category(address: &str, title: &str) -> String {
    let text = format!("{address} {title}").to_lowercase();
    let host = rules::parse(address).map(|a| a.host).unwrap_or_default();
    let real = host.is_empty() || rules::open_sites().iter().any(|s| rules::under(&host, s));
    categories()
        .into_iter()
        .find(|c| {
            // A copy shows by its own name, not by what a page elsewhere is about
            let text = if c.copy { &host } else { &text };
            !(c.copy && real)
                && (c.words == "."
                    || c.words
                        .split('|')
                        .any(|w| text.replace('-', "").contains(&w.replace("-?", "").replace('-', ""))))
        })
        .map_or_else(|| "general".into(), |c| c.id)
}

/// page\data.js: a local page can't read .json files itself. The match words are left out.
pub fn data_js(c: &Config) -> String {
    let mut reminders: Vec<_> = built_in_reminders()
        .into_iter()
        .filter(|r| !c.hidden_reminders.contains(&r.source))
        .collect();
    reminders.extend(c.reminders.iter().cloned());
    let own: Vec<_> = c
        .links
        .iter()
        .map(|Link { name, url }| json!([name, url, ""]))
        .collect();
    let cats: Vec<_> = categories()
        .into_iter()
        .map(|c| json!({ "id": c.id, "title": c.title, "links": c.links }))
        .collect();
    format!(
        "const HAYA = {};\n",
        json!({ "reminders": reminders, "own": own, "alternatives": cats })
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_category_that_fits() {
        assert_eq!(category("toongod.org/x", ""), "general");
        assert_eq!(category("e-hentai.org", ""), "general");
        assert_eq!(category("x.example/hentai", ""), "general");
        assert_eq!(category("rule-34.example", ""), "art");
        assert_eq!(category("unknown.example", "Hello"), "general");
    }

    /// If this breaks, a copy of a torrent site isn't answered with the real one, or the real one is called a copy.
    #[test]
    fn a_copy_gets_the_real_address() {
        assert_eq!(category("1337x.la", "1337x.la"), "real-1337x");
        assert_eq!(category("https://www.1377x.example/popular-xxx", ""), "real-1337x");
        assert_eq!(category("the-pirate-bay.example", ""), "real-piratebay");
        assert_eq!(category("1337x.st/popular-xxx", ""), "download");
        assert_eq!(category("x1337x.ws/cat/XXX/1/", ""), "download");
        assert_eq!(category("sukebei.nyaa.si", ""), "download");
        assert_eq!(category("google.com/search?q=1337x+xxx", ""), "download");
        for c in categories().iter().filter(|c| c.copy) {
            let host = rules::parse(&c.links[0].1).unwrap().host;
            assert!(rules::open_sites().contains(&host), "{host} must be a site we keep open");
        }
    }

    /// If this breaks, the page in the install folder lists what is blocked, or shows a reminder that was switched off.
    #[test]
    fn page_data_names_no_blocked_site_and_respects_choices() {
        let first = built_in_reminders()[0].source.clone();
        let c = Config {
            hidden_reminders: vec![first.clone()],
            links: vec![Link {
                name: "My site".into(),
                url: "https://a.example/".into(),
            }],
            ..Config::default()
        };
        let js = data_js(&c);
        assert!(!js.contains("toongod") && !js.contains("nhentai") && js.contains("My site"));
        assert!(!js.contains(&format!("\"{first}\"")));
    }
}
