
import collections, os, re, subprocess, sys

path, repo = sys.argv[1], sys.argv[2]
groups = collections.defaultdict(list)
for line in open(path, encoding="utf-8"):
    cid, ref, key, seen = line.rstrip("\n").split("\t")
    prefix = key
    while True:
        trimmed = re.sub(r"-[0-9a-f]{8}$", "", prefix)
        if trimmed == prefix:
            break
        prefix = trimmed
    groups[(ref, prefix)].append((seen, cid))

doomed = []
for items in groups.values():
    items.sort(reverse=True)          # newest access first
    doomed.extend(cid for _, cid in items[1:])

print(f"{len(groups)} groups, deleting {len(doomed)} older caches")
failed = 0
for cid in doomed:
    result = subprocess.run(
        ["gh", "api", "-X", "DELETE", f"repos/{repo}/actions/caches/{cid}"],
        capture_output=True, text=True,
    )
    if result.returncode == 0:
        print(f"deleted {cid}")
    else:
        # 404 means it was recycled while we were looking at it.
        print(f"skip {cid}: {result.stderr.strip()[:120]}")
        failed += 1
if failed:
    print(f"note: {failed} caches were already gone")