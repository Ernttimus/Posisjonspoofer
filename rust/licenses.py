"""Samler lisenstekstene til alle Rust-bibliotekene i programmet: python licenses.py UTFIL"""
import json, pathlib, subprocess, sys

data = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"],
    check=True, capture_output=True, encoding="utf-8").stdout)
nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
used, queue = set(), [data["resolve"]["root"]]
while queue:
    current = queue.pop()
    if current not in used:
        used.add(current)
        queue += [d["pkg"] for d in nodes[current]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]

parts, missing = ["Third-party software in Posisjonspoofer.exe\n"], []
# Noen biblioteker oppgir MIT uten å legge ved teksten. Da brukes standardteksten.
mit = "Permission is hereby" + pathlib.Path("../LICENSE").read_text(encoding="utf-8").split("Permission is hereby", 1)[1].rstrip()
leaflet = pathlib.Path("web/leaflet-LICENSE.txt").read_text(encoding="utf-8")
parts.append(f"{'=' * 78}\nLeaflet\n\n{leaflet}")
for package in sorted(data["packages"], key=lambda p: (p["name"], p["version"])):
    if package["id"] not in used or package["id"] == data["resolve"]["root"]:
        continue
    folder = pathlib.Path(package["manifest_path"]).parent
    files = [f for f in sorted(folder.iterdir())
             if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"))]
    if not files:
        missing.append(package["name"])
    text = "\n\n".join(f.read_text(encoding="utf-8", errors="replace").strip() for f in files)
    if not files and "MIT" in (package["license"] or ""):
        text = mit
    authors = ", ".join(package["authors"])
    parts.append(f"{'=' * 78}\n{package['name']} {package['version']}\nLicense: {package['license']}\n"
                 f"{'Authors: ' + authors if authors else ''}\n{package['repository'] or ''}\n\n{text}\n")
pathlib.Path(sys.argv[1]).write_text("\n".join(parts), encoding="utf-8", newline="\n")
print(len(parts) - 1, "biblioteker. Uten egen lisensfil:", ", ".join(missing) or "ingen")
