import os, re, glob
lock = open("src-tauri/Cargo.lock", encoding="utf-8").read()
pkgs = re.findall(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"\n(?:source = "([^"]*)"\n)?', lock)
src_pkgs = [(n, v) for n, v, s in pkgs if s]
print("lockfile packages:", len(pkgs), "registry/git:", len(src_pkgs))
reg = os.path.join(os.environ["USERPROFILE"], ".cargo", "registry")
tot_src = tot_crate = 0; matched = 0
def size(p):
    if os.path.isfile(p): return os.path.getsize(p)
    t = 0
    for root, _, files in os.walk(p):
        for f in files:
            try: t += os.path.getsize(os.path.join(root, f))
            except OSError: pass
    return t
# index registry entries by name-version once
idx = {}
for kind in ("src", "cache"):
    for d in glob.glob(os.path.join(reg, kind, "*")):
        for e in os.listdir(d):
            base = e[:-6] if e.endswith(".crate") else e
            m = re.match(r"^(.*)-(\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.\-]+)?)$", base)
            if m: idx.setdefault((m.group(1), m.group(2)), []).append(os.path.join(d, e))
for n, v in src_pkgs:
    hits = idx.get((n, v))
    if hits:
        matched += 1
        for h in hits:
            if h.endswith(".crate"): tot_crate += size(h)
            else: tot_src += size(h)
print(f"matched {matched}/{len(src_pkgs)}")
print(f"registry src: {tot_src/2**20:.0f} MiB, .crate cache: {tot_crate/2**20:.0f} MiB, total: {(tot_src+tot_crate)/2**20:.0f} MiB")
g = os.path.join(os.environ["USERPROFILE"], ".cargo", "git")
print(f"git checkouts+db: {size(g)/2**20:.0f} MiB")
