//! Blocks every DNS server except the filtering ones and those on the local network, plus known encrypted DNS servers.
use crate::rules::guards;
use std::net::{Ipv4Addr, Ipv6Addr};
use windows::core::BSTR;
use windows::Win32::Foundation::{VARIANT_FALSE, VARIANT_TRUE};
use windows::Win32::NetworkManagement::WindowsFirewall::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

const GROUP: &str = "Haya Guard";

struct Rule {
    name: String,
    protocol: i32,
    ports: &'static str,
    addresses: String,
}

/// The gaps between the allowed ranges, as `first-last` pairs.
fn gaps(mut allowed: Vec<(u128, u128)>, first: u128, last: u128) -> Vec<(u128, u128)> {
    allowed.sort();
    let mut out = vec![];
    let mut at = first;
    for (a, b) in allowed {
        if a > at {
            out.push((at, (a - 1).min(last)));
        }
        at = at.max(b.saturating_add(1));
        if at > last {
            return out;
        }
    }
    out.push((at, last));
    out
}

fn v4_range(s: &str) -> Option<(u128, u128)> {
    let (ip, bits) = s.split_once('/').unwrap_or((s, "32"));
    let (ip, bits) = (u32::from(ip.parse::<Ipv4Addr>().ok()?), bits.parse::<u32>().ok()?);
    let host = u32::MAX.checked_shr(bits).unwrap_or(0);
    Some(((ip & !host) as u128, (ip | host) as u128))
}

/// An address on the local network. The rules below leave those reachable.
pub fn is_local(ip: &str) -> bool {
    v4_range(ip).is_some_and(|(ip, _)| {
        guards()
            .local_ranges
            .iter()
            .filter_map(|r| v4_range(r))
            .any(|(a, b)| (a..=b).contains(&ip))
    })
}

/// Every public address that isn't one of the filtering servers.
fn other_servers() -> String {
    let g = guards();
    let filters = || g.family.iter().chain(Some(&g.exception));
    let v4: Vec<_> = filters()
        .flat_map(|r| &r.v4)
        .chain(&g.local_ranges)
        .filter_map(|s| v4_range(s))
        .collect();
    let v6: Vec<_> = filters()
        .flat_map(|r| &r.v6)
        .filter_map(|s| s.parse::<Ipv6Addr>().ok())
        .map(|i| (u128::from(i), u128::from(i)))
        .collect();
    // 2000::/3 is the whole public IPv6 range
    let (from, to) = (0x2000u128 << 112, (0x4000u128 << 112) - 1);
    let mut out: Vec<String> = gaps(v4, 0, u32::MAX as u128)
        .into_iter()
        .map(|(a, b)| format!("{}-{}", Ipv4Addr::from(a as u32), Ipv4Addr::from(b as u32)))
        .collect();
    out.extend(
        gaps(v6, from, to)
            .into_iter()
            .map(|(a, b)| format!("{}-{}", Ipv6Addr::from(a), Ipv6Addr::from(b))),
    );
    out.join(",")
}

fn rules() -> Vec<Rule> {
    let (others, open) = (other_servers(), guards().open_resolvers.join(","));
    let mut out = vec![];
    for (label, protocol) in [("TCP", 6), ("UDP", 17)] {
        out.push(Rule {
            name: format!("Haya Guard name filter {label}"),
            protocol,
            ports: "53,853",
            addresses: others.clone(),
        });
        out.push(Rule {
            name: format!("Haya Guard private lookups {label}"),
            protocol,
            ports: "443",
            addresses: open.clone(),
        });
    }
    out
}

fn open() -> windows::core::Result<INetFwRules> {
    // SAFETY: COM is initialised on this thread first; a second initialisation is harmless.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance::<_, INetFwPolicy2>(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)?.Rules()
    }
}

/// Remembers how Windows writes back each rule's addresses, to notice an edited rule.
#[derive(Default)]
pub struct Firewall {
    seen: Vec<(String, String)>,
}

impl Firewall {
    fn intact(&self, all: &INetFwRules, r: &Rule) -> bool {
        // SAFETY: plain COM getters on a live object.
        unsafe {
            let Ok(f) = all.Item(&BSTR::from(&r.name)) else {
                return false;
            };
            let addresses = f.RemoteAddresses().unwrap_or_default().to_string();
            f.Enabled().is_ok_and(|e| e == VARIANT_TRUE)
                && f.Action().is_ok_and(|a| a == NET_FW_ACTION_BLOCK)
                && f.Direction().is_ok_and(|d| d == NET_FW_RULE_DIR_OUT)
                && f.Protocol().is_ok_and(|p| p == r.protocol)
                && self.seen.iter().any(|(n, a)| *n == r.name && *a == addresses)
        }
    }

    pub fn apply(&mut self) -> windows::core::Result<bool> {
        let all = open()?;
        let mut changed = false;
        for r in rules() {
            if self.intact(&all, &r) {
                continue;
            }
            let name = BSTR::from(&r.name);
            // SAFETY: COM calls on live objects. The new rule is added before old copies of it could matter: Remove takes
            // one rule of that name at a time, and only ours use it.
            unsafe {
                while all.Item(&name).is_ok() {
                    all.Remove(&name)?;
                }
                let f: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
                f.SetName(&name)?;
                f.SetGrouping(&BSTR::from(GROUP))?;
                f.SetProtocol(r.protocol)?;
                f.SetRemotePorts(&BSTR::from(r.ports))?;
                f.SetRemoteAddresses(&BSTR::from(&r.addresses))?;
                f.SetDirection(NET_FW_RULE_DIR_OUT)?;
                f.SetAction(NET_FW_ACTION_BLOCK)?;
                f.SetProfiles(NET_FW_PROFILE2_ALL.0)?;
                f.SetEnabled(VARIANT_TRUE)?;
                all.Add(&f)?;
                let written = all.Item(&name)?.RemoteAddresses()?.to_string();
                self.seen.retain(|(n, _)| *n != r.name);
                self.seen.push((r.name, written));
            }
            changed = true;
        }
        Ok(changed)
    }

    pub fn is_on(&self) -> bool {
        open().is_ok_and(|all| rules().iter().all(|r| self.intact(&all, r)))
    }
}

pub fn remove() -> windows::core::Result<()> {
    remove_named(&rules().into_iter().map(|r| r.name).collect::<Vec<_>>())
}

pub fn remove_named(names: &[String]) -> windows::core::Result<()> {
    let all = open()?;
    for n in names {
        let name = BSTR::from(n);
        // SAFETY: COM calls on a live object.
        unsafe {
            while let Ok(f) = all.Item(&name) {
                let _ = f.SetEnabled(VARIANT_FALSE);
                all.Remove(&name)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(ip: &str) -> bool {
        let ip = u32::from(ip.parse::<Ipv4Addr>().unwrap());
        other_servers().split(',').filter(|r| !r.contains(':')).any(|r| {
            let (a, b) = r.split_once('-').unwrap();
            (u32::from(a.parse::<Ipv4Addr>().unwrap())..=u32::from(b.parse::<Ipv4Addr>().unwrap())).contains(&ip)
        })
    }

    /// If this breaks, either any DNS server works again, or the PC loses its internet.
    #[test]
    fn only_filtering_and_local_servers_are_reachable() {
        for ip in [
            "1.1.1.1",
            "1.1.1.4",
            "8.8.8.8",
            "9.9.9.9",
            "94.140.14.14",
            "185.228.168.9",
            "223.255.255.255",
        ] {
            assert!(covered(ip), "{ip} must be blocked");
        }
        for ip in [
            "1.1.1.3",
            "1.0.0.3",
            "1.1.1.2",
            "94.140.14.15",
            "185.228.168.10",
            "192.168.1.1",
            "10.0.0.1",
            "172.31.0.1",
            "100.100.100.100",
            "127.0.0.1",
            "224.0.0.251",
        ] {
            assert!(!covered(ip), "{ip} must stay reachable");
        }
        assert!(other_servers().contains("2606:4700:4700::1114-"));
    }

    #[test]
    fn gaps_between_ranges() {
        assert_eq!(gaps(vec![(5, 6), (3, 5), (9, 9)], 0, 10), [(0, 2), (7, 8), (10, 10)]);
        assert_eq!(gaps(vec![(0, 10)], 0, 10), []);
    }
}
