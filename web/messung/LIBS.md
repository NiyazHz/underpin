# Bibliotheken für Playwright-Chromium (nur Messung, benutzerlokal)

Der Server (Debian 12) hat keine Desktop-Bibliotheken und keine Schriften. Für die headless-Messung wurden am
25.10.2026, vom Menschen freigegeben (Option A), 21 Debian-12-Pakete benutzerlokal entpackt. Kein apt, kein sudo,
keine Maintainer-Skripte, nichts systemweit.

**Prüfkette:**
1. `InRelease` von deb.debian.org (bookworm, Version 12.15) mit `gpgv --keyring /usr/share/keyrings/debian-archive-keyring.gpg` geprüft.
2. SHA256 von `main/binary-amd64/Packages.xz` gegen `InRelease` geprüft.
3. SHA256 jedes `.deb` gegen `Packages` geprüft.

Auflösung der Abhängigkeiten (ohne bereits installierte Pakete): `pw_libs_aufloesen.py`.

**Entpacken:** `dpkg-deb -x <paket>.deb ~/.local/lib/pw-libs` (17 MB). Dazu eine eigene `etc/fonts/fonts.conf`, die nur auf
`~/.local/lib/pw-libs/usr/share/fonts` zeigt.

**Benutzung:** nur über `messung/mit-libs.sh`. Das Skript setzt `LD_LIBRARY_PATH` und `FONTCONFIG_FILE` nur für den
einen Aufruf, nicht in `.bashrc` oder einem Profil.

| Paket | Version | Größe | Grund | SHA256 (Anfang) |
|---|---|---|---|---|
| libglib2.0-0 | 2.74.6-2+deb12u9 | 1370 KB | fehlte | `7ff85197685d89e1…` |
| libnss3 | 2:3.87.1-1+deb12u2 | 1301 KB | fehlte | `bb4339de2e76be98…` |
| libnspr4 | 2:4.35-1 | 110 KB | fehlte | `6cca09767e94e4b5…` |
| libatk1.0-0 | 2.46.0-5 | 48 KB | fehlte | `909dd661e03760a9…` |
| libatk-bridge2.0-0 | 2.46.0-5 | 63 KB | fehlte | `fbb07714fdd3fdee…` |
| libatspi2.0-0 | 2.46.0-5 | 73 KB | fehlte | `1c0332f3b712a8e5…` |
| libxcomposite1 | 1:0.4.5-1 | 16 KB | fehlte | `4c26ebf519d2ebc2…` |
| libxdamage1 | 1:1.1.6-1 | 14 KB | fehlte | `fcdf7e4c29b307ba…` |
| libxfixes3 | 1:6.0.0-2 | 22 KB | fehlte | `1cd616396ff2ecae…` |
| libxrandr2 | 2:1.5.2-2+b1 | 38 KB | fehlte | `e2e10b672085ddf1…` |
| libgbm1 | 22.3.6-1+deb12u2 | 37 KB | fehlte | `4323840f2b7b3e10…` |
| libxkbcommon0 | 1.5.0-1 | 103 KB | fehlte | `e3fe045b9a33a101…` |
| libasound2 | 1.2.8-1+b1 | 353 KB | fehlte | `44c77b076a7b11ae…` |
| at-spi2-common | 2.46.0-5 | 157 KB | Abhängigkeit von libatk1.0-0 | `441bc1c6cefdc01f…` |
| libxi6 | 2:1.8-1+b1 | 82 KB | Abhängigkeit von libatspi2.0-0 | `6c2fb5f241b31178…` |
| libxrender1 | 1:0.9.10-1.1 | 32 KB | Abhängigkeit von libxrandr2 | `b2a6d160578f3592…` |
| libdrm2 | 2.4.114-1+b1 | 36 KB | Abhängigkeit von libgbm1 | `be18fb670797ba32…` |
| libwayland-server0 | 1.21.0-1 | 35 KB | Abhängigkeit von libgbm1 | `df0396221d7b7944…` |
| libasound2-data | 1.2.8-1 | 20 KB | Abhängigkeit von libasound2 | `fe0780d2d3674b29…` |
| libdrm-common | 2.4.114-1 | 6 KB | Abhängigkeit von libdrm2 | `32f9664138b38b22…` |
| fonts-dejavu-core | 2.37-6 | 1042 KB | keine Schriften auf dem Server (Renderer brach ab) | `8892669e51aab4dc…` |

**Hinweis zur Sicherheit:** Es sind die Stände von bookworm main (12.15), nicht die aus debian-security. Benutzt werden
sie nur von headless-Chromium gegen 127.0.0.1.

## Wieder entfernen

```
rm -rf ~/.local/lib/pw-libs          # die entpackten Debian-Pakete (17 MB)
rm -rf ~/.cache/ms-playwright        # Playwright-Browser (278 MB)
rm -rf ~/.local/node-v24.22.1-linux-x64   # Node.js (208 MB), nur falls nicht mehr zum Bauen gebraucht
rm -rf web/node_modules              # npm-Abhängigkeiten (im Repo, gitignored)
```

Sonst wurde nichts verändert: keine Profil-Dateien, keine Systempfade.
