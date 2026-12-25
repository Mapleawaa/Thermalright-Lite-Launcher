"""Collect Cargo license texts for the locked Windows graph, including build dependencies."""
import json
import subprocess
from pathlib import Path

metadata = subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version", "1",
    "--filter-platform", "x86_64-pc-windows-msvc",
])
packages = sorted((p for p in json.loads(metadata)["packages"] if p["source"]),
                  key=lambda p: (p["name"], p["version"]))
roots = {p["name"]: Path(p["manifest_path"]).parent for p in packages}
# Some published crates omit the license shared by their workspace.
fallback = {
    "selectors": roots["cssparser"] / "LICENSE",
    "alloc-stdlib": roots["alloc-no-stdlib"] / "LICENSE",
    "tauri-plugin": roots["tauri"] / "LICENSE-MIT",
}
texts = {}
out = ["Thermalright-Lite-Launcher / Windows x64",
       "Third-party components retain their own terms. Unmodified crate sources,",
       "including MPL-2.0 files, are available from the exact URLs below.",
       "WebView2 Runtime is a system prerequisite and is not bundled.",
       "NSIS 3.11 installer engine: https://nsis.sourceforge.io/License", ""]
for pkg in packages:
    name, version = pkg["name"], pkg["version"]
    root = Path(pkg["manifest_path"]).parent
    files = sorted(f for f in root.iterdir() if f.is_file() and
                   f.name.lower().startswith(("license", "licence", "copying", "notice")))
    if not files:
        files = [Path("packaging/webview2-rs.LICENSE") if name.startswith("webview2-com")
                 else fallback[name]]
    refs = []
    for f in files:
        body = f.read_text(encoding="utf-8-sig").strip()
        refs.append(str(texts.setdefault(body, len(texts) + 1)))
    out.append(f"{name} {version} | {pkg['license']} | texts {', '.join(refs)}")
    out.append(f"https://crates.io/api/v1/crates/{name}/{version}/download")
for body, number in texts.items():
    out.extend(["", f"===== {number} =====", body])
for package, version in [("daisyui","5.8.3"), ("lucide-static","1.96.0")]:
    out.extend(["", f"===== {package} {version} =====",
                Path(f"packaging/{package}.LICENSE").read_text(encoding="utf-8")])
Path("target/bundle/THIRD-PARTY-NOTICES.txt").write_text("\n".join(out), encoding="utf-8")
print(f"{len(packages)} packages, {len(texts)} license texts")
