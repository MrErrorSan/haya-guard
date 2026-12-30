"""Turns StevenBlack's porn-only hosts list (MIT) into engine/data/sites.bin: sorted 64-bit fingerprints, no names.

Usage: python engine/tools/make-sites.py [hosts file]   (downloads the current list when no file is given)
"""
import pathlib, re, struct, sys, urllib.request

URL = "https://raw.githubusercontent.com/StevenBlack/hosts/master/alternates/porn-only/hosts"
root = pathlib.Path(__file__).resolve().parents[2]


def fingerprint(host):  # FNV-1a, the same as rules::fingerprint
    h = 0xCBF29CE484222325
    for b in host.encode():
        h = (h ^ b) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
    return h


def names(file):
    lines = (root / file).read_text("utf-8-sig").splitlines()
    return {l.strip().lower() for l in lines if l.strip() and not l.startswith("#")}


text = pathlib.Path(sys.argv[1]).read_text("utf-8") if len(sys.argv) > 1 else urllib.request.urlopen(URL, timeout=60).read().decode()
hosts = {re.sub(r"^www\.", "", h.lower()) for h in re.findall(r"^0\.0\.0\.0 +(\S+\.[a-zA-Z][\w-]+)", text, re.M)}
# Useful sites that also host 18+ pages are checked page by page instead
useful = names("allow-sites.txt") | names("mixed-sites.txt")
hosts -= {h for h in hosts if h in useful}
if len(hosts) < 50_000:
    sys.exit(f"only {len(hosts)} sites: the list looks wrong, nothing written")
out = b"".join(struct.pack("<Q", f) for f in sorted({fingerprint(h) for h in hosts}))
(root / "engine/data/sites.bin").write_bytes(out)
print(len(hosts), "sites,", len(out), "bytes")
