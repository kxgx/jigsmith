import yaml, glob
class L(yaml.SafeLoader): pass
def nodup(loader, node, deep=False):
    m = {}
    for k, v in node.value:
        key = loader.construct_object(k, deep=deep)
        if key in m: raise yaml.YAMLError(f"dup key {key!r} line {k.start_mark.line+1}")
        m[key] = loader.construct_object(v, deep=deep)
    return m
L.add_constructor(yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, nodup)
for f in sorted(glob.glob(".github/workflows/*.yml")):
    d = yaml.load(open(f, encoding="utf-8"), Loader=L)
    print(f, "OK jobs:", list(d["jobs"]))
    if "cache-prune" in f:
        print("  concurrency:", d.get("concurrency"), "| perms:", d.get("permissions"))
