"""Resolves the missing libraries for Playwright Chromium against Debian 12 (bookworm, main).
Verification chain: InRelease (checked with gpgv beforehand) -> SHA256 of Packages.xz -> SHA256 per .deb.
Leaves out packages that are already installed on the system. Downloads nothing but Packages.xz; prints the plan as JSON.
Usage: python -I pw_libs_resolve.py <debs directory with InRelease> <package>...
"""
import hashlib
import json
import lzma
import pathlib
import re
import subprocess
import sys
import urllib.request

BASE = "https://deb.debian.org/debian/"


def sha256(b):
    return hashlib.sha256(b).hexdigest()


def main(directory, roots):
    directory = pathlib.Path(directory)
    inrelease = (directory / "InRelease").read_text()
    sha_part = inrelease.split("SHA256:")[1]
    m = re.search(r"^ ([0-9a-f]{64})\s+(\d+)\s+main/binary-amd64/Packages\.xz$", sha_part, re.M)
    expected = m.group(1)
    path = directory / "Packages.xz"
    if not path.exists():
        path.write_bytes(urllib.request.urlopen(BASE + "dists/bookworm/main/binary-amd64/Packages.xz").read())
    raw = path.read_bytes()
    assert sha256(raw) == expected, "Packages.xz: hash does not match InRelease"
    packages = {}
    for block in lzma.decompress(raw).decode().split("\n\n"):
        f = {}
        for line in block.splitlines():
            if line and not line.startswith(" ") and ":" in line:
                k, v = line.split(":", 1)
                f[k] = v.strip()
        if "Package" in f:
            packages[f["Package"]] = f
    installed = set(subprocess.run(["dpkg-query", "-W", "-f=${Package}\n"], capture_output=True, text=True).stdout.split())
    provided = {}
    for p in packages.values():
        for v in p.get("Provides", "").split(","):
            v = v.strip().split(" ")[0]
            if v:
                provided.setdefault(v, []).append(p["Package"])
    plan, todo, why = [], list(roots), {w: "root" for w in roots}
    seen = set()
    while todo:
        n = todo.pop(0)
        if n in seen or n in installed:
            continue
        seen.add(n)
        p = packages[n]
        plan.append({"package": n, "version": p["Version"], "file": p["Filename"], "sha256": p["SHA256"], "size": int(p["Size"]), "why": why[n]})
        for dep in (p.get("Depends", "") + "," + p.get("Pre-Depends", "")).split(","):
            dep = dep.strip()
            if not dep:
                continue
            alternatives = [a.strip().split(" ")[0].split(":")[0] for a in dep.split("|")]
            if any(a in installed or any(x in installed for x in provided.get(a, [])) for a in alternatives):
                continue
            choice = next((a for a in alternatives if a in packages), None) or next((provided[a][0] for a in alternatives if a in provided), None)
            if choice and choice not in seen:
                why.setdefault(choice, f"dependency of {n}")
                todo.append(choice)
    print(json.dumps({"release": re.search(r"^Version: (.+)$", inrelease, re.M).group(1), "packages": plan, "total_bytes": sum(x["size"] for x in plan)}, indent=1))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
