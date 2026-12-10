import yaml, pathlib
doc = yaml.safe_load(open(".github/workflows/cache-prune.yml", encoding="utf-8"))
run = doc["jobs"]["prune"]["steps"][1]["run"]
start = run.index("<<'PY'") + len("<<'PY'")
end = run.index("\nPY\n")
pathlib.Path("_t/prune.py").write_text(run[start:end], encoding="utf-8")
print("extracted", len(run[start:end].splitlines()), "lines")
