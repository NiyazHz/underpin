"""Löst die fehlenden Bibliotheken für Playwright-Chromium gegen Debian 12 (bookworm, main) auf.
Prüfkette: InRelease (vorher mit gpgv geprüft) -> SHA256 von Packages.xz -> SHA256 je .deb.
Nimmt keine Pakete auf, die auf dem System schon installiert sind. Lädt nichts, nur Plan auf stdout (JSON).
Aufruf: python -I aufloesen.py <debs-verzeichnis mit InRelease> <paket>...
"""
import hashlib
import json
import lzma
import pathlib
import re
import subprocess
import sys
import urllib.request

BASIS = "https://deb.debian.org/debian/"


def sha256(b):
    return hashlib.sha256(b).hexdigest()


def main(verz, wurzeln):
    verz = pathlib.Path(verz)
    inrelease = (verz / "InRelease").read_text()
    sha_teil = inrelease.split("SHA256:")[1]
    m = re.search(r"^ ([0-9a-f]{64})\s+(\d+)\s+main/binary-amd64/Packages\.xz$", sha_teil, re.M)
    erwartet = m.group(1)
    pfad = verz / "Packages.xz"
    if not pfad.exists():
        pfad.write_bytes(urllib.request.urlopen(BASIS + "dists/bookworm/main/binary-amd64/Packages.xz").read())
    roh = pfad.read_bytes()
    assert sha256(roh) == erwartet, "Packages.xz: Hash passt nicht zu InRelease"
    pakete = {}
    for block in lzma.decompress(roh).decode().split("\n\n"):
        f = {}
        for zeile in block.splitlines():
            if zeile and not zeile.startswith(" ") and ":" in zeile:
                k, v = zeile.split(":", 1)
                f[k] = v.strip()
        if "Package" in f:
            pakete[f["Package"]] = f
    installiert = set(subprocess.run(["dpkg-query", "-W", "-f=${Package}\n"], capture_output=True, text=True).stdout.split())
    bereitgestellt = {}
    for p in pakete.values():
        for v in p.get("Provides", "").split(","):
            v = v.strip().split(" ")[0]
            if v:
                bereitgestellt.setdefault(v, []).append(p["Package"])
    plan, offen, warum = [], list(wurzeln), {w: "Wurzel" for w in wurzeln}
    gesehen = set()
    while offen:
        n = offen.pop(0)
        if n in gesehen or n in installiert:
            continue
        gesehen.add(n)
        p = pakete[n]
        plan.append({"paket": n, "version": p["Version"], "datei": p["Filename"], "sha256": p["SHA256"], "groesse": int(p["Size"]), "warum": warum[n]})
        for dep in (p.get("Depends", "") + "," + p.get("Pre-Depends", "")).split(","):
            dep = dep.strip()
            if not dep:
                continue
            alternativen = [a.strip().split(" ")[0].split(":")[0] for a in dep.split("|")]
            if any(a in installiert or any(x in installiert for x in bereitgestellt.get(a, [])) for a in alternativen):
                continue
            wahl = next((a for a in alternativen if a in pakete), None) or next((bereitgestellt[a][0] for a in alternativen if a in bereitgestellt), None)
            if wahl and wahl not in gesehen:
                warum.setdefault(wahl, f"Abhängigkeit von {n}")
                offen.append(wahl)
    print(json.dumps({"release": re.search(r"^Version: (.+)$", inrelease, re.M).group(1), "pakete": plan, "summe_bytes": sum(x["groesse"] for x in plan)}, indent=1))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
