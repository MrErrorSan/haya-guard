//! Decides whether an address or a page title is 18+. Pure: no system calls, nothing stored or logged.
use crate::config::Config;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct Resolver {
    pub id: String,
    /// A safe name this filter blocks, to prove that it filters.
    pub test: Option<String>,
    pub v4: Vec<String>,
    pub v6: Vec<String>,
}

#[derive(Deserialize)]
pub struct Browser {
    pub process: String,
    pub policy: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub extra: BTreeMap<String, u32>,
}

#[derive(Deserialize)]
pub struct Titles {
    pub starts: Vec<String>,
    pub contains: Vec<String>,
    pub ends: Vec<String>,
}

/// Everything in data/guards.json.
#[derive(Deserialize)]
pub struct Guards {
    pub family: Vec<Resolver>,
    pub reachable_name: String,
    /// Addresses that filters send blocked names to.
    pub block_pages: Vec<Ipv4Addr>,
    pub exception: Resolver,
    pub open_resolvers: Vec<String>,
    pub local_ranges: Vec<String>,
    /// Left alone always.
    pub never_adapters: Vec<String>,
    /// Left alone unless they carry the internet.
    pub skip_adapters: Vec<String>,
    /// One-word endings that a home or company network may use for its own names.
    pub private_endings: Vec<String>,
    pub browsers: Vec<Browser>,
    pub private_buttons: Vec<String>,
    pub private_titles: Titles,
    pub download_titles: Vec<String>,
    pub download_words: Vec<String>,
    pub search_hosts: Vec<String>,
    pub help_words: Vec<String>,
    pub code_hosts: Vec<String>,
    pub code_words: Vec<String>,
}

pub fn guards() -> &'static Guards {
    static G: OnceLock<Guards> = OnceLock::new();
    G.get_or_init(|| serde_json::from_str(include_str!("../data/guards.json")).expect("data/guards.json is valid"))
}

fn lines(text: &'static str) -> Vec<String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_lowercase)
        .collect()
}

/// What the browsers' own block lists get: sites and sections. Sections keep their case, which browsers compare.
pub fn browser_blocks(c: &Config) -> Vec<String> {
    let paths = include_str!("../../adult-paths.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let sites = vpn_sites().iter().chain(adult_sites()).chain(&c.blocked);
    sites.cloned().chain(paths.map(String::from)).collect()
}

macro_rules! list {
    ($name:ident, $file:literal) => {
        pub fn $name() -> &'static [String] {
            static L: OnceLock<Vec<String>> = OnceLock::new();
            L.get_or_init(|| lines(include_str!(concat!("../../", $file))))
        }
    };
}
list!(adult_sites, "adult-sites.txt");
list!(adult_paths, "adult-paths.txt");
list!(open_sites, "allow-sites.txt");
list!(words, "keywords.txt");
list!(mixed_sites, "mixed-sites.txt");
list!(mixed_words, "mixed-words.txt");
list!(vpn_sites, "vpn-sites.txt");
list!(vpn_apps, "vpn-apps.txt");

/// True when `host` is `site` or one of its subdomains.
pub fn under(host: &str, site: &str) -> bool {
    host.strip_suffix(site)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

fn in_list(host: &str, list: &[String]) -> bool {
    list.iter().any(|s| under(host, s))
}

/// Does `text` contain `word`? A leading `*` also matches inside longer words. A `-` in the word matches any separator.
/// Both must be lower case.
pub fn has_word(text: &str, word: &str) -> bool {
    let (inner, word) = match word.strip_prefix('*') {
        Some(w) => (true, w),
        None => (false, word),
    };
    let (t, w) = (text.as_bytes(), word.as_bytes());
    if w.is_empty() || t.len() < w.len() {
        return false;
    }
    let same = |a: u8, b: u8| a == b || (b == b'-' && b"-_ +.".contains(&a));
    (0..=t.len() - w.len()).any(|i| {
        let end = i + w.len();
        t[i..end].iter().zip(w).all(|(a, b)| same(*a, *b))
            && (inner
                || ((i == 0 || !t[i - 1].is_ascii_alphanumeric())
                    && (end == t.len() || !t[end].is_ascii_alphanumeric())))
    })
}

fn has_any(text: &str, words: &[String]) -> bool {
    words.iter().any(|w| has_word(text, w))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| b.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(c) => {
                out.push(c);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// An address split into its lower-case host and everything after it. `None` for browser pages, files and local hosts.
pub struct Address {
    pub host: String,
    pub rest: String,
}

pub fn parse(url: &str) -> Option<Address> {
    let url = url.trim().to_lowercase();
    let rest = match url.split_once("://") {
        Some(("http" | "https", r)) => r,
        Some((scheme, _)) if scheme.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') => return None,
        _ => &url,
    };
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(cut);
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    if authority.starts_with('[') {
        return None; // IPv6 literal
    }
    let host = authority.split(':').next().unwrap_or(authority).trim_end_matches('.');
    if host == "localhost" || !host.contains('.') || host.contains(' ') {
        return None;
    }
    if let Ok(IpAddr::V4(ip)) = host.parse() {
        if ip.is_loopback() || ip.is_private() || ip.is_link_local() {
            return None;
        }
    }
    Some(Address {
        host: host.strip_prefix("www.").unwrap_or(host).to_string(),
        rest: percent_decode(tail),
    })
}

/// A bare site name from what someone typed: `https://www.Example.com/page` gives `example.com`.
pub fn site_name(input: &str) -> Option<String> {
    let host = parse(input)?.host;
    let label =
        |l: &str| !l.is_empty() && l.len() <= 63 && l.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    (host.split('.').all(label) && host.parse::<IpAddr>().is_err() && host.len() <= 253).then_some(host)
}

fn is_search(host: &str) -> bool {
    guards().search_hosts.iter().any(|s| match s.strip_suffix('*') {
        // google.com, google.co.uk, google.com.pk: at most two short labels after the name
        Some(stem) => host.split_once(stem).is_some_and(|(before, tld)| {
            (before.is_empty() || before == "m.")
                && tld.len() <= 7
                && tld.split('.').count() <= 2
                && tld.split('.').all(|l| l.len() <= 3)
        }),
        None => host == s || host.strip_prefix("m.") == Some(s),
    })
}

fn is_code_tool(host: &str, text: &str) -> bool {
    let text = text.replace("uncensored", "").replace("censored", "");
    in_list(host, &guards().code_hosts) && guards().code_words.iter().any(|w| text.contains(w.as_str()))
}

/// Sorted 64-bit fingerprints of known 18+ sites: a second list that works without the filtering DNS.
pub struct HostSet(&'static [u8]);

pub fn fingerprint(host: &str) -> u64 {
    host.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

impl HostSet {
    pub fn bundled() -> Self {
        HostSet(include_bytes!("../data/sites.bin"))
    }

    pub fn len(&self) -> usize {
        self.0.len() / 8
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn at(&self, i: usize) -> u64 {
        u64::from_le_bytes(self.0[i * 8..i * 8 + 8].try_into().unwrap())
    }

    fn has(&self, f: u64) -> bool {
        let (mut lo, mut hi) = (0, self.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            match self.at(mid).cmp(&f) {
                std::cmp::Ordering::Equal => return true,
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
            }
        }
        false
    }

    /// The host itself or any parent with at least two labels.
    pub fn contains(&self, host: &str) -> bool {
        let mut h = host;
        while h.contains('.') {
            if self.has(fingerprint(h)) {
                return true;
            }
            h = h.split_once('.').map_or("", |(_, r)| r);
        }
        false
    }
}

/// What the lists alone say about a site.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Site {
    Blocked,
    Open,
    /// Not on any list: the filtering DNS decides.
    Unknown,
}

pub fn site(host: &str, c: &Config) -> Site {
    if in_list(host, &c.blocked) || in_list(host, adult_sites()) || in_list(host, vpn_sites()) {
        Site::Blocked
    } else if in_list(host, open_sites()) || in_list(host, &c.allowed) {
        Site::Open
    } else if HostSet::bundled().contains(host) {
        Site::Blocked
    } else {
        Site::Unknown
    }
}

/// Is this site 18+ for certain, so that nobody can allow it from the app?
pub fn is_adult_site(host: &str) -> bool {
    in_list(host, adult_sites()) || HostSet::bundled().contains(host) || has_any(host, words())
}

/// Should the page at `url` with this window title be replaced?
pub fn is_explicit(url: &str, title: &str, c: &Config) -> bool {
    let g = guards();
    let title = title.to_lowercase();
    if g.download_titles.iter().any(|w| title.contains(w.as_str())) && has_any(&title, &g.download_words) {
        return true;
    }
    let Some(a) = parse(url) else { return false };
    if site(&a.host, c) == Site::Blocked {
        return true;
    }
    let full = format!("{}{}", a.host, a.rest);
    if adult_paths().iter().any(|p| full.starts_with(p.trim_end_matches('*'))) {
        return true;
    }
    let listed = |t: &str| has_any(t, words()) || has_any(t, &c.words);
    if listed(&full) && !is_code_tool(&a.host, &full) && !(is_search(&a.host) && has_any(&full, &g.help_words)) {
        return true;
    }
    let mixed = in_list(&a.host, mixed_sites()) || in_list(&a.host, open_sites()) || in_list(&a.host, &c.allowed);
    mixed && (listed(&title) || has_any(&title, mixed_words())) && !is_code_tool(&a.host, &title)
}

/// A page that is blocked or fails to load shows its bare site name as the window title.
pub fn failed_host(title: &str) -> Option<String> {
    let first = title.split_whitespace().next()?;
    let last = first.rsplit_once('.')?.1;
    (last.len() >= 2 && last.chars().all(|c| c.is_ascii_alphabetic() || c == '-'))
        .then(|| site_name(first))
        .flatten()
}

/// The button that a private window has in the browser's own toolbar.
pub fn is_private_button(name: &str) -> bool {
    let n = name.to_lowercase();
    guards().private_buttons.iter().any(|b| n.starts_with(b.as_str()))
}

pub fn is_private_title(title: &str) -> bool {
    let t = title.to_lowercase();
    let p = &guards().private_titles;
    p.starts.iter().any(|s| t.starts_with(s.as_str()))
        || p.contains.iter().any(|s| t.contains(s.as_str()))
        || p.ends.iter().any(|s| t.ends_with(s.as_str()))
}

/// Matches a process name (without .exe) against vpn-apps.txt, where a trailing `*` means "starts with".
pub fn is_bypass_app(process: &str) -> bool {
    let p = process.to_lowercase();
    vpn_apps().iter().any(|a| match a.strip_suffix('*') {
        Some(stem) => p.starts_with(stem),
        None => p == *a,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn explicit(url: &str) -> bool {
        is_explicit(url, "", &Config::default())
    }

    /// The address list of the scripts that came before the app. If this breaks, the app protects less than the scripts,
    /// or blocks sites people need.
    #[test]
    fn addresses_match_the_scripts() {
        for url in [
            "google.com/search?q=free+porn",
            "somesite.com/hentai-list",
            "x.com/search?q=nsfw",
            "reddit.com/r/rule34/",
            "site.com/sex%20video/1",
            "1337x.to/popular-xxx",
            "1337x.to/category-search/abc/XXX/1/",
            "thepiratebay.org/browse/501",
            "thepiratebay.org/search.php?q=top100:500",
            "x1337x.ws/popular-xxx",
            "1337x.st/cat/XXX/1/",
            "randomsite.com/stop-porn",
            "https://www.1337x.to/cat/XXX/1/",
        ] {
            assert!(explicit(url), "should be blocked: {url}");
        }
        for url in [
            "x1337x.ws/cat/Games/1/",
            "1337x.st/torrent/1/Ubuntu/",
            "google.com/search?q=how+to+quit+porn",
            "youtube.com/results?search_query=porn+addiction+islam",
            "1337x.to/torrent/123/Ubuntu-24/",
            "thepiratebay.org/browse/401",
            "fitgirl-repacks.site/elden-ring/",
            "nyaa.si/?q=one+piece",
            "youtube.com/watch?v=dQw4w9WgXcQ",
            "claude.ai/new",
            "asurascans.com/comics/solo",
            "visitessex.com/",
            "github.com/java/javascript",
            "linkedin.com/in/someone",
            "localhost:3000/xxx",
            "instagram.com/reels/",
            "facebook.com/",
            "denuded.org/a",
            "http://192.168.1.4/xxx",
            "file:///c:/xxx.html",
            "chrome://settings/?search=xxx",
        ] {
            assert!(!explicit(url), "should stay open: {url}");
        }
    }

    /// If this breaks, a look-alike of a local or search address switches the word check off.
    #[test]
    fn exemptions_cannot_be_borrowed_by_other_sites() {
        for url in [
            "10.example.com/xxx",
            "localhost.example.com/xxx",
            "google.example.com/porn?stop",
            "notgithub.com/porn-filter",
            "https://github.com@example.com/porn-filter",
            "ftpx.example.com/porn",
        ] {
            assert!(explicit(url), "should be blocked: {url}");
        }
    }

    #[test]
    fn titles_on_mixed_sites() {
        let c = Config::default();
        for (url, title, want) in [
            (
                "deviantart.com/a/art/Forest-1",
                "Forest Wallpaper by A on DeviantArt",
                false,
            ),
            ("deviantart.com/a/art/x-1", "Topless study by A on DeviantArt", true),
            ("github.com/a/nsfw-detector", "GitHub - a/nsfw-detector", false),
            ("github.com/a/b", "GitHub - a/b: hentai downloader", true),
            ("medium.com/x", "Lingerie market report", false),
            ("github.com/a/theme", "GitHub - a/theme: dark theme", false),
            ("", "Some XXX pack - 1337x", true),
            ("", "Java 21 torrent", false),
        ] {
            assert_eq!(is_explicit(url, title, &c), want, "{title}");
        }
    }

    /// If this breaks, a site someone blocked opens, or an allowed site stays shut.
    #[test]
    fn own_choices_apply_but_never_open_an_18_plus_site() {
        let c = Config {
            blocked: vec!["games.example".into()],
            allowed: vec!["shop.example".into(), "toongod.org".into()],
            words: vec!["casino".into()],
            ..Config::default()
        };
        assert_eq!(site("www2.games.example", &c), Site::Blocked);
        assert_eq!(site("notgames.example", &c), Site::Unknown);
        assert_eq!(site("shop.example", &c), Site::Open);
        assert_eq!(site("toongod.org", &c), Site::Blocked);
        assert!(is_explicit("news.example/best-casino", "", &c));
        assert_eq!(site("sukebei.nyaa.si", &c), Site::Blocked);
        assert_eq!(site("nyaa.si", &c), Site::Open);
    }

    #[test]
    fn site_names_from_what_people_type() {
        assert_eq!(
            site_name(" https://www.Example.com/a?b ").as_deref(),
            Some("example.com")
        );
        assert_eq!(site_name("example.com:8080").as_deref(), Some("example.com"));
        for bad in [
            "",
            "word",
            "two words.com",
            "http://",
            "8.8.8.8",
            "a..com",
            "chrome://settings",
        ] {
            assert_eq!(site_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn failed_pages_and_private_windows_by_title() {
        assert_eq!(
            failed_host("nudity.testcategory.com - Google Chrome").as_deref(),
            Some("nudity.testcategory.com")
        );
        assert_eq!(failed_host("Example Domain - Google Chrome"), None);
        assert_eq!(failed_host("report.v2 final"), None);
        assert!(is_private_title("New Incognito tab - Google Chrome (Incognito)"));
        assert!(is_private_title("Mozilla Firefox Private Browsing"));
        assert!(!is_private_title("Inbox - Google Chrome"));
        assert!(
            is_private_button("Incognito (2)")
                && is_private_button("You're Private")
                && !is_private_button("Profile 1")
        );
    }

    /// If this breaks, a VPN runs, or Tailscale (remote access) gets closed.
    #[test]
    fn bypass_apps_by_process_name() {
        assert!(is_bypass_app("ProtonVPN.Client"));
        assert!(is_bypass_app("tor"));
        assert!(!is_bypass_app("tailscaled"));
        assert!(!is_bypass_app("torrent"));
    }

    #[test]
    fn bundled_list_is_sorted_and_finds_subdomains() {
        let s = HostSet::bundled();
        assert!(s.len() > 10_000, "only {} sites", s.len());
        assert!((1..s.len()).all(|i| s.at(i - 1) < s.at(i)));
        assert!(!s.contains("example.com") && !s.contains("youtube.com") && !s.contains("com"));
    }
}
