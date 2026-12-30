//! Asks one DNS server about one name, past the Windows cache, to learn whether the filter blocks it.
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Answer {
    Blocked,
    Open,
    /// The name doesn't exist, or has no address.
    None,
}

fn query(id: u16, name: &str) -> Option<Vec<u8>> {
    let mut q = Vec::with_capacity(name.len() + 18);
    q.extend(id.to_be_bytes());
    q.extend([1, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    for label in name.split('.') {
        if label.is_empty() || label.len() > 63 || !label.is_ascii() {
            return None;
        }
        q.push(label.len() as u8);
        q.extend(label.bytes());
    }
    q.extend([0, 0, 1, 0, 1]);
    Some(q)
}

fn skip_name(b: &[u8], mut i: usize) -> Option<usize> {
    loop {
        match *b.get(i)? {
            0 => return Some(i + 1),
            n if n >= 0xC0 => return Some(i + 2),
            n => i += n as usize + 1,
        }
    }
}

/// Filters answer a blocked name with 0.0.0.0, with NXDOMAIN, or with the address of their own block page.
fn read(id: u16, b: &[u8], block_pages: &[Ipv4Addr]) -> Option<Answer> {
    let u16_at = |i: usize| Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]));
    if u16_at(0)? != id || b.get(2)? & 0x80 == 0 {
        return None;
    }
    match b.get(3)? & 0x0F {
        0 => {}
        3 => return Some(Answer::None),
        _ => return None, // a server error isn't an answer
    }
    let mut i = 12;
    for _ in 0..u16_at(4)? {
        i = skip_name(b, i)? + 4;
    }
    for _ in 0..u16_at(6)? {
        i = skip_name(b, i)?;
        let (kind, len) = (u16_at(i)?, u16_at(i + 8)? as usize);
        let data = b.get(i + 10..i + 10 + len)?;
        if kind == 1 && len == 4 {
            let ip = Ipv4Addr::new(data[0], data[1], data[2], data[3]);
            return Some(if ip.is_unspecified() || block_pages.contains(&ip) {
                Answer::Blocked
            } else {
                Answer::Open
            });
        }
        i += 10 + len;
    }
    Some(Answer::None)
}

/// `None` means no reply. Never treat that as "not blocked".
pub fn ask(server: &str, name: &str, timeout: Duration) -> Option<Answer> {
    let ip: IpAddr = server.parse().ok()?;
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(7, |d| d.subsec_nanos() as u16);
    let q = query(id, name)?;
    let sock = UdpSocket::bind(if ip.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }).ok()?;
    sock.connect(SocketAddr::new(ip, 53)).ok()?;
    sock.set_read_timeout(Some(timeout)).ok()?;
    sock.send(&q).ok()?;
    let mut buf = [0u8; 1500];
    let n = sock.recv(&mut buf).ok()?;
    read(id, &buf[..n], &crate::rules::guards().block_pages)
}

/// Does this family filter answer, and block its own test name if it has one?
pub fn works(r: &crate::rules::Resolver) -> bool {
    let (name, want) = match &r.test {
        Some(t) => (t.as_str(), Answer::Blocked),
        None => (crate::rules::guards().reachable_name.as_str(), Answer::Open),
    };
    r.v4.iter().any(|s| ask(s, name, Duration::from_secs(2)) == Some(want))
}

/// Picks the family filter to use. `works[i]` says whether filter `i` answers and blocks the test name. Prefers the
/// first; stays put when none answers, because then the internet is down, not the filter.
pub fn pick(current: usize, works: &[bool]) -> usize {
    works.iter().position(|w| *w).unwrap_or(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(id: u16, code: u8, ips: &[[u8; 4]]) -> Vec<u8> {
        let mut b = query(id, "a.example").unwrap();
        b[2] = 0x81;
        b[3] = 0x80 | code;
        b[7] = ips.len() as u8;
        for ip in ips {
            b.extend([0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4]);
            b.extend(ip);
        }
        b
    }

    /// If this breaks, blocked pages show a browser error instead of the reminder page, or open pages get replaced.
    #[test]
    fn reads_each_kind_of_answer() {
        let page = [Ipv4Addr::new(9, 9, 9, 1)];
        assert_eq!(read(5, &reply(5, 0, &[[0, 0, 0, 0]]), &page), Some(Answer::Blocked));
        assert_eq!(read(5, &reply(5, 0, &[[9, 9, 9, 1]]), &page), Some(Answer::Blocked));
        assert_eq!(read(5, &reply(5, 0, &[[1, 2, 3, 4]]), &page), Some(Answer::Open));
        assert_eq!(read(5, &reply(5, 3, &[]), &page), Some(Answer::None));
        assert_eq!(read(5, &reply(5, 2, &[]), &page), None);
        assert_eq!(read(6, &reply(5, 0, &[[0, 0, 0, 0]]), &page), None);
        for cut in 0..40 {
            let _ = read(5, &reply(5, 0, &[[1, 2, 3, 4]])[..cut], &page); // must not panic
        }
    }

    #[test]
    fn falls_back_to_another_filter_and_returns() {
        assert_eq!(pick(0, &[false, true, true]), 1);
        assert_eq!(pick(1, &[true, true, true]), 0);
        assert_eq!(pick(1, &[false, false, false]), 1);
    }
}
