#!/usr/bin/env python3
"""Writes ui/adhosts.txt: the big list of ad and tracker domains the Android app blocks.

Source: StevenBlack/hosts (MIT license). Download its "hosts" and "license.txt" files, then run:

    python3 -I packaging/adhosts.py path/to/hosts path/to/license.txt

The license text is written at the top of the list, as the license asks.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DOMAIN = re.compile(r"[a-z0-9_-]+(\.[a-z0-9_-]+)+")


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    hosts = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
    license_text = pathlib.Path(sys.argv[2]).read_text(encoding="utf-8").strip()
    date = re.search(r"^# Date: (.+)$", hosts, re.M)
    domains = set()
    for line in hosts.splitlines():
        parts = line.split("#", 1)[0].split()
        if len(parts) < 2 or parts[0] != "0.0.0.0":
            continue
        for name in parts[1:]:
            name = name.lower().rstrip(".")
            if name != "0.0.0.0" and DOMAIN.fullmatch(name):
                domains.add(name)
    if len(domains) < 10000:
        raise SystemExit(f"only {len(domains)} domains: is this the right file?")
    head = ["# Ad and tracker domains for RM Browser's ad blocker (Android).",
            "# From StevenBlack/hosts (https://github.com/StevenBlack/hosts)"
            + (f", list of {date.group(1).strip()}." if date else "."),
            "#"]
    head += [("# " + line).rstrip() for line in license_text.splitlines()]
    out = ROOT / "ui" / "adhosts.txt"
    out.write_text("\n".join(head + sorted(domains)) + "\n", encoding="utf-8")
    print(f"{len(domains)} domains, {out.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
