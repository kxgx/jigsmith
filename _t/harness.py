import subprocess, sys, types, io

calls = []

def fake_run(cmd, **kw):
    calls.append(cmd)
    cid = cmd[-1].rsplit("/", 1)[-1]
    if cid == "1010":
        return types.SimpleNamespace(returncode=1, stdout="",
            stderr="gh: Resource not accessible by integration (HTTP 403)")
    if cid == "1012":
        return types.SimpleNamespace(returncode=1, stdout="", stderr="gh: Not Found (HTTP 404)")
    return types.SimpleNamespace(returncode=0, stdout="", stderr="")

subprocess.run = fake_run

rows = [
    ("1001", "refs/heads/master", "v0-rust-ubuntu-24.04-rust-Linux-X64-aaaaaaaa-bbbbbbbb", "2026-12-01T00:00:00Z"),
    ("1002", "refs/heads/master", "v0-rust-ubuntu-24.04-rust-Linux-X64-cccccccc-dddddddd", "2026-12-09T00:00:00Z"),
    ("1003", "refs/heads/master", "v0-rust-windows-latest-rust-Windows-X64-eeeeeeee-ffffffff", "2026-12-02T00:00:00Z"),
    ("1004", "refs/heads/master", "v0-rust-windows-latest-rust-Windows-X64-11111111-22222222", "2026-12-08T00:00:00Z"),
    ("1005", "refs/heads/master", "node-cache-Linux-x64-npm-0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", "2026-12-07T00:00:00Z"),
    ("1006", "refs/heads/master", "node-cache-Windows-x64-npm-fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210", "2026-12-07T00:00:00Z"),
    ("1007", "refs/tags/v0.1.0", "v0-rust-release-x86_64-pc-windows-msvc-build-Windows-X64-33333333-44444444", "2026-12-05T00:00:00Z"),
    ("1008", "refs/tags/v0.1.0", "v0-rust-release-x86_64-unknown-linux-gnu-build-Linux-X64-55555555-66666666", "2026-12-05T00:00:00Z"),
    ("1009", "refs/heads/master", "v0-rust-ubuntu-24.04-rust-Linux-X64-77777777-88888888-99999999", "2026-12-03T00:00:00Z"),
    ("1010", "refs/heads/master", "v0-rust-macos-latest-rust-Darwin-arm64-aaaaaaaa-11111111", "2026-12-01T00:00:00Z"),
    ("1011", "refs/heads/master", "v0-rust-macos-latest-rust-Darwin-arm64-bbbbbbbb-22222222", "2026-12-04T00:00:00Z"),
    ("1012", "refs/heads/master", "v0-rust-oldkey-master-rust-Linux-X64-12121212-12121212", "2026-12-01T00:00:00Z"),
    ("1013", "refs/heads/master", "v0-rust-oldkey-master-rust-Linux-X64-34343434-34343434", "2026-12-06T00:00:00Z"),
]
with open("_t/caches.tsv", "w", encoding="utf-8", newline="\n") as f:
    for r in rows:
        f.write("\t".join(r) + "\n")

src = open("_t/prune.py", encoding="utf-8").read()
sys.argv = ["-", "_t/caches.tsv", "kxgx/jigsmith"]
try:
    exec(compile(src, "prune.py", "exec"), {"__name__": "__main__", "sys": sys})
    print("EXIT: 0 (step would be green)")
except SystemExit as e:
    print("EXIT SystemExit:", e)
print("DELETE calls:", [c[-1].rsplit("/",1)[-1] for c in calls])


