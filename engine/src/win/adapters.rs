//! The filtering DNS on every network adapter.
use super::firewall::is_local;
use super::journal::{Adapter as Saved, Journal};
use super::wide;
use crate::rules::{guards, Resolver};
use std::io;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::AF_UNSPEC;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_SET_VALUE};
use winreg::RegKey;

pub struct Adapter {
    pub guid: String,
    pub name: String,
    pub up: bool,
    /// Uses IPv4 at all.
    v4: bool,
}

fn interface_key(guid: &str, v6: bool) -> String {
    format!(
        r"SYSTEM\CurrentControlSet\Services\Tcpip{}\Parameters\Interfaces\{guid}",
        if v6 { "6" } else { "" }
    )
}

/// The DNS servers set by hand. Empty means "from the router".
fn own_dns(guid: &str, v6: bool) -> String {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(interface_key(guid, v6))
        .and_then(|k| k.get_value("NameServer"))
        .unwrap_or_default()
}

fn value(guid: &str, name: &str) -> String {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(interface_key(guid, false))
        .and_then(|k| k.get_value(name))
        .unwrap_or_default()
}

/// A connected network's own DNS servers, as far as they are on the local network: the ones typed in before installing,
/// then the ones it offers.
fn offered(a: &Adapter, j: &Journal) -> Vec<String> {
    let typed = j.adapter(&a.guid).map(|s| s.v4.clone()).unwrap_or_default();
    let all = format!("{typed},{}", value(&a.guid, "DhcpNameServer"));
    let mut out: Vec<String> = vec![];
    for s in split(&all) {
        if is_local(s) && !out.iter().any(|o| o == s) {
            out.push(s.into());
        }
    }
    out
}

pub fn network_dns(j: &Journal) -> Vec<String> {
    list()
        .unwrap_or_default()
        .iter()
        .filter(|a| a.up)
        .flat_map(|a| offered(a, j))
        .collect()
}

/// The company domain this PC belongs to. Only an administrator can set it.
fn joined_domain() -> String {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters")
        .and_then(|k| k.get_value("Domain"))
        .unwrap_or_default()
}

/// Names that exist only on a connected network, such as `corp.example`, and the servers that know them.
pub fn local_names(j: &Journal) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = vec![];
    for a in list().unwrap_or_default().iter().filter(|a| a.up) {
        let servers = offered(a, j);
        // What an administrator set may be any name. What the network claims for itself may not.
        let names = [
            (value(&a.guid, "Domain"), true),
            (joined_domain(), true),
            (value(&a.guid, "DhcpDomain"), false),
        ];
        for (name, by_admin) in names {
            let name = name.trim_matches(['.', ' ', '\0']).to_lowercase();
            if !servers.is_empty() && is_local_name(&name, by_admin) && !out.iter().any(|(n, _)| *n == name) {
                out.push((name, servers.clone()));
            }
        }
    }
    out
}

/// A network may claim only private endings such as `office.lan`: with any other name it could take over a real site.
fn is_local_name(name: &str, by_admin: bool) -> bool {
    let labels: Vec<&str> = name.split('.').collect();
    let good = |l: &&str| !l.is_empty() && l.len() < 64 && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let private = || {
        guards()
            .private_endings
            .iter()
            .any(|e| Some(&e.as_str()) == labels.last())
    };
    labels.iter().all(good)
        && (private() || by_admin && labels.len() > 1 && crate::core::is_own_name(name))
        && !crate::rules::is_adult_site(name)
}

/// Windows can also keep DNS servers for one Wi-Fi network only. Those come before the adapter's own.
pub fn has_network_setting() -> bool {
    list().is_ok_and(|l| {
        l.iter()
            .any(|a| a.up && !split(&value(&a.guid, "ProfileNameServer")).is_empty())
    })
}

fn split(list: &str) -> Vec<&str> {
    list.split([',', ' ']).filter(|s| !s.is_empty()).collect()
}

fn is_ours(list: &str) -> bool {
    let l = split(list);
    !l.is_empty()
        && guards()
            .family
            .iter()
            .any(|r| l.iter().all(|s| r.v4.iter().chain(&r.v6).any(|o| o == s)))
}

/// Every real adapter, connected or not.
pub fn list() -> io::Result<Vec<Adapter>> {
    /// SAFETY: `p` is NULL or a NUL-terminated string.
    unsafe fn text(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let n = (0..).take_while(|&i| *p.add(i) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
    let flags = GAA_FLAG_SKIP_UNICAST
        | GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER
        | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut size = 32 * 1024u32;
    // SAFETY: the buffer is 8-byte aligned and `size` is its real length; every pointer Windows puts in the list points
    // into the buffer, which outlives the loop.
    unsafe {
        let mut buf: Vec<u64>;
        loop {
            buf = vec![0; size as usize / 8 + 1];
            match GetAdaptersAddresses(
                AF_UNSPEC as u32,
                flags,
                std::ptr::null(),
                buf.as_mut_ptr().cast(),
                &mut size,
            ) {
                0 => break,
                ERROR_BUFFER_OVERFLOW => continue,
                232 => return Ok(vec![]), // ERROR_NO_DATA: no adapters
                e => return Err(io::Error::from_raw_os_error(e as i32)),
            }
        }
        let mut out = vec![];
        let mut a = buf.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while !a.is_null() {
            let guid = std::ffi::CStr::from_ptr((*a).AdapterName.cast())
                .to_string_lossy()
                .into_owned();
            let (name, description) = (text((*a).FriendlyName), text((*a).Description));
            let is = |s: &String| name.contains(s.as_str()) || description.contains(s.as_str());
            // A virtual adapter with a gateway carries the internet: a PC that shares its card with virtual machines, or
            // one that is a virtual machine itself
            let virtual_only = (*a).FirstGatewayAddress.is_null() && guards().skip_adapters.iter().any(is);
            const IPV4_ENABLED: u32 = 0x80;
            if (*a).IfType != IF_TYPE_SOFTWARE_LOOPBACK
                && guid.starts_with('{')
                && !virtual_only
                && !guards().never_adapters.iter().any(is)
            {
                out.push(Adapter {
                    guid,
                    name,
                    up: (*a).OperStatus == IfOperStatusUp,
                    v4: (*a).Anonymous2.Flags & IPV4_ENABLED != 0,
                });
            }
            a = (*a).Next;
        }
        Ok(out)
    }
}

fn parse_guid(s: &str) -> Option<GUID> {
    let hex: String = s.chars().filter(char::is_ascii_hexdigit).collect();
    (hex.len() == 32)
        .then(|| u128::from_str_radix(&hex, 16).ok())
        .flatten()
        .map(GUID::from_u128)
}

fn set(guid: &str, v6: bool, servers: &str) -> io::Result<()> {
    let id = parse_guid(guid).ok_or(io::ErrorKind::InvalidInput)?;
    let mut text = wide(servers);
    // SAFETY: a zeroed settings block is valid; `text` outlives the call.
    let e = unsafe {
        let mut s: DNS_INTERFACE_SETTINGS = std::mem::zeroed();
        s.Version = DNS_INTERFACE_SETTINGS_VERSION1;
        s.Flags = DNS_SETTING_NAMESERVER as u64 | if v6 { DNS_SETTING_IPV6 as u64 } else { 0 };
        s.NameServer = text.as_mut_ptr();
        SetInterfaceDnsSettings(id, &s)
    };
    if e == 0 {
        return Ok(());
    }
    // An unplugged adapter: Windows reads this value when it comes back
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(interface_key(guid, v6), KEY_SET_VALUE)
        .and_then(|k| k.set_value("NameServer", &servers))
        .map_err(|_| io::Error::from_raw_os_error(e as i32))
}

fn uses(guid: &str, v6: bool, want: &[String]) -> bool {
    split(&own_dns(guid, v6)) == want.iter().map(String::as_str).collect::<Vec<_>>()
}

/// True when some adapter had to be changed.
pub fn apply(j: &mut Journal, r: &Resolver) -> io::Result<bool> {
    j.save()?;
    let mut changed = false;
    let mut last = Ok(());
    for a in list()? {
        let (v4, v6) = (own_dns(&a.guid, false), own_dns(&a.guid, true));
        if j.adapter(&a.guid).is_none() {
            // With a lost record, our own servers say nothing about the original: fall back to the router
            let original = |s: String| if j.lost && is_ours(&s) { String::new() } else { s };
            j.note_adapter(Saved {
                guid: a.guid.clone(),
                v4: original(v4),
                v6: original(v6),
            })?;
        }
        for (is6, want) in [(false, &r.v4), (true, &r.v6)] {
            if uses(&a.guid, is6, want) {
                continue;
            }
            match set(&a.guid, is6, &want.join(",")) {
                Ok(()) => changed = true,
                // An adapter without IPv6 has nothing to protect there
                Err(_) if is6 => {}
                Err(e) if a.up && a.v4 => last = Err(e),
                Err(_) => {}
            }
        }
    }
    last.map(|_| changed)
}

pub fn all_filtered() -> bool {
    list().is_ok_and(|l| {
        l.iter()
            .filter(|a| a.up && a.v4)
            .all(|a| is_ours(&own_dns(&a.guid, false)))
    })
}

/// Puts back each adapter's own DNS, unless someone changed it since.
pub fn restore(j: &Journal) -> io::Result<()> {
    let mut last = Ok(());
    for a in j.adapters() {
        for (v6, before) in [(false, &a.v4), (true, &a.v6)] {
            if is_ours(&own_dns(&a.guid, v6)) {
                if let Err(e) = set(&a.guid, v6, before) {
                    last = Err(e);
                }
            }
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_its_own_servers() {
        assert!(is_ours("1.1.1.3,1.0.0.3") && is_ours("1.1.1.3 1.0.0.3") && is_ours("2606:4700:4700::1113"));
        assert!(!is_ours("") && !is_ours("1.1.1.1,1.0.0.1") && !is_ours("1.1.1.3,8.8.8.8"));
    }

    /// If this breaks, names on a company network stop working, or a network can take over a public ending.
    #[test]
    fn local_names_are_only_ones_a_network_can_own() {
        assert!(
            is_local_name("corp.example", true) && is_local_name("office.lan", false) && is_local_name("lan", false)
        );
        assert!(!is_local_name("corp.example", false));
        for bad in ["com", "co.uk", "", "a b.c"] {
            assert!(!is_local_name(bad, true), "{bad}");
        }
        assert!(is_local("192.168.1.1") && !is_local("8.8.8.8") && !is_local("fe80::1"));
    }

    /// Read-only, on the PC running the tests.
    #[test]
    fn lists_real_adapters() {
        let l = list().unwrap();
        assert!(l.iter().all(|a| parse_guid(&a.guid).is_some()));
        assert!(!l
            .iter()
            .any(|a| a.name.contains("Tailscale") || a.name.contains("Loopback")));
    }
}
