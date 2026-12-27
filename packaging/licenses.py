#!/usr/bin/env python3
"""Writes ui/licenses.js: the open-source software inside RM Browser and its license texts.

Settings > Legal information > Open source licenses shows it. Run it again after changing a dependency:

    python3 -I packaging/licenses.py

It asks cargo which packages go into each build (not the ones only used by tests) and reads the license files
that come with them. The result is kept in the repository, so a build does not need this script.
"""
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
BUILDS = [
    ("Cargo.toml", ["x86_64-pc-windows-msvc", "x86_64-apple-darwin", "aarch64-apple-darwin",
                    "x86_64-unknown-linux-gnu"]),
    ("android-rust/rust/Cargo.toml", ["aarch64-linux-android", "armv7-linux-androideabi", "x86_64-linux-android"]),
]
NAMES = ("license", "licence", "copying", "notice", "unlicense", "copyright")

BSD3 = """Copyright (C) Microsoft Corporation. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * The name of Microsoft Corporation, or the names of its contributors
may not be used to endorse or promote products derived from this
software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""


MIT = """MIT License

Copyright (c) {who}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""


def shipped(manifest, target):
    out = subprocess.run(["cargo", "metadata", "--format-version", "1", "--manifest-path", str(ROOT / manifest),
                          "--filter-platform", target], check=True, capture_output=True, text=True).stdout
    data = json.loads(out)
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    seen, todo = set(), [data["resolve"]["root"]]
    while todo:
        here = todo.pop()
        if here in seen:
            continue
        seen.add(here)
        for dep in nodes[here]["deps"]:
            if any(k["kind"] is None for k in dep["dep_kinds"]):
                todo.append(dep["pkg"])
    seen.discard(data["resolve"]["root"])
    return [p for p in data["packages"] if p["id"] in seen]


def texts_of(package):
    folder = pathlib.Path(package["manifest_path"]).parent
    found = sorted(f for f in folder.iterdir() if f.is_file() and f.name.lower().startswith(NAMES))
    return [f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip() for f in found]


def main():
    packages = {}
    for manifest, targets in BUILDS:
        for target in targets:
            for p in shipped(manifest, target):
                packages[(p["name"], p["version"])] = p

    texts, index, rows = [], {}, []

    def keep(text):
        key = " ".join(text.split())
        if key not in index:
            index[key] = len(texts)
            texts.append(text)
        return index[key]

    apache = None
    for (name, version), p in sorted(packages.items(), key=lambda kv: (kv[0][0].lower(), kv[0][1])):
        mine = [keep(t) for t in texts_of(p) if t]
        for i in mine:
            if apache is None and texts[i].lstrip().startswith("Apache License") and len(texts[i]) > 9000:
                apache = i
        authors = ", ".join(a.split(" <")[0] for a in p.get("authors") or [])
        rows.append({"n": name, "v": version, "l": p.get("license") or "See the license text", "a": authors,
                     "u": f"https://crates.io/crates/{name}/{version}", "t": mine})
    if apache is None:
        raise SystemExit("no full Apache License text found")
    mpl = next((i for i, t in enumerate(texts) if t.lstrip().startswith("Mozilla Public License")), None)

    # A few packages come without a license file: give them the text of the license they name.
    for r in rows:
        if r["t"]:
            continue
        if "Apache-2.0" in r["l"]:
            r["t"] = [apache]
        elif r["l"] == "MIT":
            r["t"] = [keep(MIT.format(who=r["a"] or f"the {r['n']} developers"))]
        elif r["l"] == "MPL-2.0" and mpl is not None:
            r["t"] = [mpl]
        else:
            raise SystemExit(f"no license text for {r['n']} ({r['l']})")

    extra = [
        ("Rust standard library", "MIT OR Apache-2.0", "The Rust Project contributors", "https://www.rust-lang.org",
         [apache]),
        ("AndroidX (Core, AppCompat, WebKit, Lifecycle) — Android only", "Apache-2.0",
         "The Android Open Source Project", "https://developer.android.com/jetpack/androidx", [apache]),
        ("Material Components for Android — Android only", "Apache-2.0", "Google",
         "https://github.com/material-components/material-components-android", [apache]),
        ("Kotlin standard library — Android only", "Apache-2.0", "JetBrains and Kotlin contributors",
         "https://kotlinlang.org", [apache]),
        ("Microsoft Edge WebView2 Loader — Windows only", "BSD-3-Clause", "Microsoft Corporation",
         "https://developer.microsoft.com/microsoft-edge/webview2/", [keep(BSD3)]),
        ("StevenBlack/hosts (ad and tracker domain list) — Android only", "MIT", "Steven Black",
         "https://github.com/StevenBlack/hosts", [keep(MIT.format(who="Steven Black"))]),
    ]
    rows = [{"n": n, "v": "", "l": l, "a": a, "u": u, "t": t} for n, l, a, u, t in extra] + rows

    body = json.dumps({"packages": rows, "texts": texts}, ensure_ascii=False, separators=(",", ":"))
    out = ROOT / "ui" / "licenses.js"
    out.write_text("// Made by packaging/licenses.py. Do not edit by hand.\nwindow.RM_LICENSES = " + body + ";\n",
                   encoding="utf-8")
    print(f"{len(rows)} packages, {len(texts)} license texts, {out.stat().st_size // 1024} KB")
    print("without their own license file:", sum(1 for r in rows if not r["t"]))
    print("license expressions:", sorted({r["l"] for r in rows}))


if __name__ == "__main__":
    main()
