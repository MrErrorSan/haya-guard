//! Registry guards: browser rules, and name-resolution rules that let useful sites past the family filter.
use super::journal::{Data, Journal, Want};
use crate::config::Config;
use crate::rules::{self, fingerprint, guards};
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::RegKey;

pub const NAME_RULES: &str = r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig";
const COMMENT: &str = "Haya Guard";
/// High numbers, so that existing entries in the browsers' own lists are kept.
const FIRST: usize = 5001;

pub fn browsers(c: &Config) -> Vec<Want> {
    let blocks = rules::browser_blocks(c);
    let mut out = vec![];
    for b in &guards().browsers {
        let Some(policy) = &b.policy else { continue };
        let key = format!(r"SOFTWARE\Policies\{policy}");
        let mut set = |sub: &str, name: &str, d: Data| out.push(Want::new(format!("{key}{sub}"), name, d));
        if b.kind == "firefox" {
            set(r"\DNSOverHTTPS", "Enabled", Data::number(0));
            set(r"\DNSOverHTTPS", "Locked", Data::number(1));
            set(r"\Proxy", "Mode", Data::text("none"));
            set(r"\Proxy", "Locked", Data::number(1));
            for (i, s) in blocks.iter().enumerate() {
                let pattern = if s.contains('/') {
                    format!("*://*.{}*", s.trim_end_matches('*'))
                } else {
                    format!("*://*.{s}/*")
                };
                set(r"\WebsiteFilter\Block", &(FIRST + i).to_string(), Data::text(&pattern));
            }
        } else {
            set("", "BuiltInDnsClientEnabled", Data::number(0));
            set("", "DnsOverHttpsMode", Data::text("off"));
            set("", "ProxyMode", Data::text("direct"));
            set("", "ForceGoogleSafeSearch", Data::number(1));
            for (name, n) in &b.extra {
                set("", name, Data::number(*n));
            }
            for (i, s) in blocks.iter().enumerate() {
                set(r"\URLBlocklist", &(FIRST + i).to_string(), Data::text(s));
            }
        }
    }
    out
}

/// Which servers answer for which names.
pub struct Names<'a> {
    pub family: &'a [String],
    /// Names that only a connected network knows.
    pub local: Vec<(String, Vec<String>)>,
    /// For every other name, past the adapters' own settings.
    pub all: Option<Vec<String>>,
    /// False while no filter can be reached: then the exceptions can't be either.
    pub exceptions: bool,
}

/// Useful sites go to the malware-only DNS. An 18+ part of such a site stays on the family filter.
pub fn name_rules(c: &Config, n: &Names) -> Vec<Want> {
    let g = guards();
    let mut names: Vec<(&str, String)> = vec![];
    let open: Vec<&String> = if n.exceptions {
        rules::open_sites().iter().chain(&c.allowed).collect()
    } else {
        vec![]
    };
    for s in &open {
        names.push((s, g.exception.v4.join(";")));
    }
    for s in rules::adult_sites().iter().chain(&c.blocked) {
        if open.iter().any(|o| rules::under(s, o)) {
            names.retain(|(n, _)| n != s);
            names.push((s, n.family.join(";")));
        }
    }
    for (s, servers) in &n.local {
        names.retain(|(n, _)| n != s);
        names.push((s, servers.join(";")));
    }
    if let Some(servers) = &n.all {
        names.push(("", servers.join(";")));
    }
    let mut out = vec![];
    for (name, servers) in names {
        // "." alone stands for every name
        for n in [name.to_string(), format!(".{name}")]
            .into_iter()
            .filter(|n| !n.is_empty())
        {
            let id = fingerprint(&n);
            let key = format!(
                r"{NAME_RULES}\{{48415941-4755-4152-{:04X}-{:012X}}}",
                id >> 48,
                id & 0xFFFF_FFFF_FFFF
            );
            let mut set = |k: &str, d: Data| out.push(Want::new(&key, k, d));
            set("Name", Data::texts(&n));
            set("GenericDNSServers", Data::text(&servers));
            set("ConfigOptions", Data::number(8));
            set("Version", Data::number(2));
            set("Comment", Data::text(COMMENT));
            set("DisplayName", Data::text(""));
            set("IPSECCARestriction", Data::text(""));
        }
    }
    out
}

fn our_names() -> Vec<String> {
    let Ok(rules) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(NAME_RULES) else {
        return vec![];
    };
    let comment = |k: &String| rules.open_subkey(k)?.get_value::<String, _>("Comment");
    rules
        .enum_keys()
        .flatten()
        .filter(|k| comment(k).is_ok_and(|c| c == COMMENT))
        .collect()
}

/// Some of our name rules are in place.
pub fn has_our_names() -> bool {
    !our_names().is_empty()
}

/// For the uninstall, after the journal did its work: a rule left behind could send every name to a server that is gone.
pub fn remove_our_names() -> std::io::Result<()> {
    let left = our_names();
    if left.is_empty() {
        return Ok(());
    }
    let rules = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(NAME_RULES, KEY_READ | KEY_WRITE)?;
    left.iter().try_for_each(|k| rules.delete_subkey_all(k))
}

/// Settings from someone else that send this browser, or the whole PC, through a proxy. Only the ones that need an
/// administrator count: anyone can set a proxy for themselves.
pub fn has_company_proxy(j: &Journal, key: &str) -> bool {
    const WINDOWS: &str = r"Microsoft\Windows\CurrentVersion\Internet Settings";
    let any = |key: &str, names: &[&str]| {
        names
            .iter()
            .any(|n| j.read(key, n).is_some_and(|d| d != Data::text("")))
    };
    let for_everyone =
        j.read(&format!(r"SOFTWARE\Policies\{WINDOWS}"), "ProxySettingsPerUser") == Some(Data::number(0));
    any(
        key,
        &[
            "ProxyServer",
            "ProxyPacUrl",
            "ProxySettings",
            "HTTPProxy",
            "SSLProxy",
            "SOCKSProxy",
            "AutoConfigURL",
        ],
    ) || for_everyone && any(&format!(r"SOFTWARE\{WINDOWS}"), &["ProxyServer", "AutoConfigURL"])
}

/// The DNS client reads its rules again.
pub fn reload_names() {
    super::service::notify_dns_client();
    super::run("ipconfig.exe", &["/flushdns"]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// If this breaks, a browser ignores the filter or loses its block list.
    #[test]
    fn every_browser_gets_its_rules() {
        let c = Config {
            blocked: vec!["games.example".into()],
            ..Config::default()
        };
        let w = browsers(&c);
        let has = |path: &str, d: Data| w.iter().any(|w| w.path == path && w.data == d);
        assert!(has(r"SOFTWARE\Policies\Google\Chrome", Data::text("off")));
        assert!(has(
            r"SOFTWARE\Policies\Microsoft\Edge\URLBlocklist",
            Data::text("games.example")
        ));
        assert!(
            has(
                r"SOFTWARE\Policies\Google\Chrome\URLBlocklist",
                Data::text("1337x.to/cat/XXX")
            ),
            "section case is kept"
        );
        assert!(has(
            r"SOFTWARE\Policies\Mozilla\Firefox\WebsiteFilter\Block",
            Data::text("*://*.games.example/*")
        ));
        // Browsers ignore entries past 1000
        assert!(
            w.iter()
                .filter(|w| w.path.ends_with(r"Google\Chrome\URLBlocklist"))
                .count()
                < 700
        );
    }

    #[test]
    fn an_18_plus_part_of_a_useful_site_stays_filtered() {
        let family = ["1.1.1.3".to_string(), "1.0.0.3".into()];
        let rules = |exceptions: bool| {
            let local = vec![("corp.example".to_string(), vec!["10.0.0.1".to_string()])];
            let all = (!exceptions).then(|| vec!["10.0.0.1".to_string()]);
            name_rules(
                &Config::default(),
                &Names {
                    family: &family,
                    local,
                    all,
                    exceptions,
                },
            )
        };
        let has = |w: &[Want], n: &str| w.iter().any(|x| x.data == Data::texts(n));
        assert!(has(&rules(true), ".corp.example") && !has(&rules(true), "."));
        assert!(has(&rules(false), ".") && !has(&rules(false), ".nyaa.si"));
        let w = rules(true);
        let servers = |name: &str| {
            let key = &w.iter().find(|x| x.data == Data::texts(name)).unwrap().path;
            w.iter()
                .find(|x| &x.path == key && x.name == "GenericDNSServers")
                .unwrap()
                .data
                .clone()
        };
        assert_eq!(servers(".nyaa.si"), Data::text("1.1.1.2;1.0.0.2"));
        assert_eq!(servers(".sukebei.nyaa.si"), Data::text("1.1.1.3;1.0.0.3"));
    }
}
