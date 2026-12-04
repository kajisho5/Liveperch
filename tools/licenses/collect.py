#!/usr/bin/env python3
"""Writes the list of the parts Liveperch ships, with their licences (issue #18).

usage: python3 tools/licenses/collect.py            write the two files below
       python3 tools/licenses/collect.py --check    exit 1 if they are not up to date

Writes:
  src-tauri/licenses/third-party.json   read by the window's licences screen (src/Licences.tsx)
  src-tauri/licenses/THIRD-PARTY-LICENSES.txt   installed with the app (tauri.conf.json,
                                                bundle.resources), with LICENSE.txt

What counts as shipped:
  - Rust: every crate the app (`liveperch`) depends on for running, on Windows and on both kinds
    of Mac, from `cargo metadata`. Build scripts, procedural macros and the crates only they use
    run while building and are not in the app, so they are left out. Liveperch's own crates are
    left out too: they are under Liveperch's licence (LICENSE).
  - The Rust standard library, which is built into every Rust program.
  - npm: the window's dependencies (package.json "dependencies") and what they depend on, from
    the files in node_modules. Tailwind CSS and Vite are build tools, but some of their code is
    in the built window (Tailwind's base styles, Vite's module preload helper), so they are in.
  - The typeface inside reports (crates/core/fonts), which is IBM Plex Sans, as in the window.

Each part's licence texts are its own files (LICENSE*, COPYING*, NOTICE*, ...). The few crates
published without one get theirs from tools/licenses/texts/, taken from their source
repositories; see EXTRA below. Nothing here is fetched: run `cargo fetch` and `npm ci` first.
"""
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(ROOT, "src-tauri", "licenses")
TARGETS = ["x86_64-pc-windows-msvc", "aarch64-apple-darwin", "x86_64-apple-darwin"]
LICENCE_FILE = re.compile(r"^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE)([-._].*)?$", re.I)
TEXTS = os.path.join(ROOT, "tools", "licenses", "texts")

# Crates published without a licence file: where their text comes from (tools/licenses/texts/).
EXTRA = {
    # https://github.com/dropbox/rust-alloc-no-stdlib/blob/master/LICENSE (alloc-stdlib lives there)
    "alloc-stdlib": ["rust-alloc-no-stdlib-LICENSE"],
    # https://github.com/wravery/webview2-rs/blob/main/LICENSE
    "webview2-com": ["webview2-rs-LICENSE"],
    "webview2-com-macros": ["webview2-rs-LICENSE"],
    "webview2-com-sys": ["webview2-rs-LICENSE"],
    # selectors (https://github.com/servo/stylo) is MPL-2.0, whose text is the same for everyone;
    # this copy is from cssparser, from the same project.
    "selectors": ["MPL-2.0-from-cssparser"],
}
# https://github.com/madsmtm/objc2/blob/main/LICENSE.md (and the three files it names), taken on
# 2026-12-04: objc2, block2, objc2-foundation and objc2-encode are MIT; the others there are
# "Zlib OR Apache-2.0 OR MIT".
for name in ["objc2", "block2", "objc2-foundation", "objc2-encode"]:
    EXTRA[name] = ["objc2-LICENSE-MIT.txt"]
for name in ["dispatch2", "objc2-app-kit", "objc2-core-foundation", "objc2-core-graphics", "objc2-exception-helper",
             "objc2-io-surface", "objc2-quartz-core", "objc2-uniform-type-identifiers", "objc2-web-kit"]:
    EXTRA[name] = ["objc2-LICENSE-ZLIB.txt", "objc2-LICENSE-APACHE.txt", "objc2-LICENSE-MIT.txt"]

MISSING = []

# Built into the window although they are build tools (see above).
NPM_BUILT_IN = ["tailwindcss", "vite"]


def cargo_parts():
    parts = {}
    for target in TARGETS:
        meta = json.loads(
            subprocess.run(
                ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
                cwd=ROOT, check=True, capture_output=True, text=True,
            ).stdout
        )
        packages = {p["id"]: p for p in meta["packages"]}
        nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
        app = next(p["id"] for p in meta["packages"] if p["name"] == "liveperch" and p["source"] is None)
        seen, todo = set(), [app]
        while todo:
            node = todo.pop()
            if node in seen:
                continue
            seen.add(node)
            for dep in nodes[node]["deps"]:
                if not any(k["kind"] is None for k in dep["dep_kinds"]):
                    continue  # dev- and build-dependencies
                package = packages[dep["pkg"]]
                if any("proc-macro" in t["kind"] for t in package["targets"]):
                    continue  # runs inside the compiler
                todo.append(dep["pkg"])
        for node in seen:
            p = packages[node]
            if p["source"] is None:
                continue  # Liveperch's own crates
            key = (p["name"], p["version"])
            if key in parts:
                parts[key]["targets"].add(target)
                continue
            folder = os.path.dirname(p["manifest_path"])
            files = sorted(f for f in os.listdir(folder) if LICENCE_FILE.match(f) and os.path.isfile(os.path.join(folder, f)))
            if p.get("license_file") and p["license_file"] not in files:
                files.append(p["license_file"])
            texts = [(f, read(os.path.join(folder, f))) for f in files]
            if not texts:
                if p["name"] not in EXTRA:
                    MISSING.append(f"{p['name']} {p['version']} ({p.get('repository')})")
                    continue
                texts = [(f, read(os.path.join(TEXTS, f))) for f in EXTRA[p["name"]]]
            if not p.get("license"):
                sys.exit(f"{p['name']} {p['version']} does not say its licence")
            parts[key] = {
                "name": p["name"],
                "version": p["version"],
                "licence": p["license"],
                "source": p.get("repository") or f"https://crates.io/crates/{p['name']}",
                "texts": texts,
                "targets": {target},
            }
    out = []
    for part in parts.values():
        targets = part.pop("targets")
        part["where"] = "app" if len(targets) == len(TARGETS) else ("app, Windows" if targets == {"x86_64-pc-windows-msvc"} else "app, macOS")
        out.append(part)
    return out


def rust_std():
    return {
        "name": "The Rust Standard Library",
        "version": "",
        "licence": "MIT OR Apache-2.0",
        "source": "https://github.com/rust-lang/rust",
        "where": "app",
        "texts": [("LICENSE-MIT", read(os.path.join(TEXTS, "rust-LICENSE-MIT"))), ("LICENSE-APACHE", read(os.path.join(TEXTS, "rust-LICENSE-APACHE")))],
    }


def npm_parts():
    package = json.load(open(os.path.join(ROOT, "package.json")))
    todo = list(package["dependencies"]) + NPM_BUILT_IN
    seen, out = set(), []
    while todo:
        name = todo.pop()
        if name in seen:
            continue
        seen.add(name)
        folder = os.path.join(ROOT, "node_modules", name)
        meta = json.load(open(os.path.join(folder, "package.json")))
        if name not in NPM_BUILT_IN:
            todo.extend(meta.get("dependencies", {}))
        files = sorted(f for f in os.listdir(folder) if LICENCE_FILE.match(f))
        if not files:
            sys.exit(f"{name} has no licence file")
        repository = meta.get("repository")
        if isinstance(repository, dict):
            repository = repository.get("url")
        out.append({
            "name": name,
            "version": meta["version"],
            "licence": meta["license"],
            "source": clean_url(repository) if repository else f"https://www.npmjs.com/package/{name}",
            "where": "window",
            "texts": [(f, read(os.path.join(folder, f))) for f in files],
        })
    return out


def report_font():
    return {
        "name": "IBM Plex Sans (in reports)",
        "version": "",
        "licence": "OFL-1.1",
        "source": "https://github.com/IBM/plex",
        "where": "reports",
        "texts": [("OFL.txt", read(os.path.join(ROOT, "crates", "core", "fonts", "OFL.txt")))],
    }


def clean_url(url):
    url = re.sub(r"^git\+", "", url)
    url = re.sub(r"^git://", "https://", url)
    url = re.sub(r"\.git$", "", url)
    return url


def read(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        return f.read().replace("\r\n", "\n").strip() + "\n"


def build():
    rust = cargo_parts()
    if MISSING:
        sys.exit("no licence file; add these to EXTRA:\n  " + "\n  ".join(sorted(set(MISSING))))
    parts = rust + [rust_std()] + npm_parts() + [report_font()]
    parts.sort(key=lambda p: (p["name"].lower(), p["version"]))
    # The same text is kept once; each part points to it.
    texts, index = [], {}
    for part in parts:
        ids = []
        for name, text in part.pop("texts"):
            if text not in index:
                index[text] = len(texts)
                texts.append(text)
            ids.append({"file": name, "text": index[text]})
        part["texts"] = ids
    data = {"parts": parts, "texts": texts}
    as_json = json.dumps(data, ensure_ascii=False, indent=1) + "\n"
    return as_json, as_text(data)


def as_text(data):
    lines = [
        "Liveperch: licences of the parts it ships",
        "",
        "Liveperch itself is under the MIT licence (LICENSE.txt, installed with this file).",
        "It is not affiliated with Blackmagic Design.",
        "",
        "Liveperch is built with the parts below. Each one is listed with its version, its",
        "licence as its authors state it, where its source is, where it is in Liveperch",
        "(app: the program; window: the screens; reports: the saved report files), and the",
        "numbers of its licence texts. The texts follow the list; a text several parts share",
        "is written once.",
        "",
    ]
    for part in data["parts"]:
        title = part["name"] + (" " + part["version"] if part["version"] else "")
        refs = ", ".join(f"[{t['text'] + 1}] {t['file']}" for t in part["texts"])
        lines += [title, f"    {part['licence']}  |  {part['where']}  |  {part['source']}", f"    {refs}"]
    for i, text in enumerate(data["texts"]):
        users = [p["name"] + (" " + p["version"] if p["version"] else "") for p in data["parts"] if any(t["text"] == i for t in p["texts"])]
        lines += ["", "=" * 78, f"[{i + 1}] for " + ", ".join(users), "=" * 78, "", text.rstrip("\n")]
    return "\n".join(lines) + "\n"


def main():
    as_json, as_txt = build()
    files = {"third-party.json": as_json, "THIRD-PARTY-LICENSES.txt": as_txt}
    if "--check" in sys.argv:
        stale = [n for n, text in files.items() if not os.path.exists(os.path.join(OUT, n)) or read_raw(os.path.join(OUT, n)) != text]
        if stale:
            sys.exit("not up to date: " + ", ".join(stale) + " (run python3 tools/licenses/collect.py)")
        print("up to date")
        return
    os.makedirs(OUT, exist_ok=True)
    for n, text in files.items():
        with open(os.path.join(OUT, n), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    data = json.loads(as_json)
    print(f"{len(data['parts'])} parts, {len(data['texts'])} different texts")


def read_raw(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


if __name__ == "__main__":
    main()
