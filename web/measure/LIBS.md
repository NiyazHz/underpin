# Libraries for Playwright Chromium (measurements only, user-local)

The development server (Debian 12) has no desktop libraries and no fonts. For the headless measurements, 21 Debian 12
packages were unpacked user-locally on 2026-10-25, approved by the author (option A). No apt, no sudo, no maintainer
scripts, nothing system-wide.

**Verification chain:**
1. `InRelease` from deb.debian.org (bookworm, version 12.15) verified with `gpgv --keyring /usr/share/keyrings/debian-archive-keyring.gpg`.
2. SHA256 of `main/binary-amd64/Packages.xz` checked against `InRelease`.
3. SHA256 of every `.deb` checked against `Packages`.

Dependency resolution (without packages that are already installed): `pw_libs_resolve.py`.

**Unpacking:** `dpkg-deb -x <package>.deb ~/.local/lib/pw-libs` (17 MB). Plus a separate `etc/fonts/fonts.conf` that only
points to `~/.local/lib/pw-libs/usr/share/fonts`.

**Use:** only via `measure/with-libs.sh`. The script sets `LD_LIBRARY_PATH` and `FONTCONFIG_FILE` for that one call only,
not in `.bashrc` or a profile.

| Package | Version | Size | Reason | SHA256 (prefix) |
|---|---|---|---|---|
| libglib2.0-0 | 2.74.6-2+deb12u9 | 1370 KB | missing | `7ff85197685d89e1…` |
| libnss3 | 2:3.87.1-1+deb12u2 | 1301 KB | missing | `bb4339de2e76be98…` |
| libnspr4 | 2:4.35-1 | 110 KB | missing | `6cca09767e94e4b5…` |
| libatk1.0-0 | 2.46.0-5 | 48 KB | missing | `909dd661e03760a9…` |
| libatk-bridge2.0-0 | 2.46.0-5 | 63 KB | missing | `fbb07714fdd3fdee…` |
| libatspi2.0-0 | 2.46.0-5 | 73 KB | missing | `1c0332f3b712a8e5…` |
| libxcomposite1 | 1:0.4.5-1 | 16 KB | missing | `4c26ebf519d2ebc2…` |
| libxdamage1 | 1:1.1.6-1 | 14 KB | missing | `fcdf7e4c29b307ba…` |
| libxfixes3 | 1:6.0.0-2 | 22 KB | missing | `1cd616396ff2ecae…` |
| libxrandr2 | 2:1.5.2-2+b1 | 38 KB | missing | `e2e10b672085ddf1…` |
| libgbm1 | 22.3.6-1+deb12u2 | 37 KB | missing | `4323840f2b7b3e10…` |
| libxkbcommon0 | 1.5.0-1 | 103 KB | missing | `e3fe045b9a33a101…` |
| libasound2 | 1.2.8-1+b1 | 353 KB | missing | `44c77b076a7b11ae…` |
| at-spi2-common | 2.46.0-5 | 157 KB | dependency of libatk1.0-0 | `441bc1c6cefdc01f…` |
| libxi6 | 2:1.8-1+b1 | 82 KB | dependency of libatspi2.0-0 | `6c2fb5f241b31178…` |
| libxrender1 | 1:0.9.10-1.1 | 32 KB | dependency of libxrandr2 | `b2a6d160578f3592…` |
| libdrm2 | 2.4.114-1+b1 | 36 KB | dependency of libgbm1 | `be18fb670797ba32…` |
| libwayland-server0 | 1.21.0-1 | 35 KB | dependency of libgbm1 | `df0396221d7b7944…` |
| libasound2-data | 1.2.8-1 | 20 KB | dependency of libasound2 | `fe0780d2d3674b29…` |
| libdrm-common | 2.4.114-1 | 6 KB | dependency of libdrm2 | `32f9664138b38b22…` |
| fonts-dejavu-core | 2.37-6 | 1042 KB | no fonts on the server (the renderer aborted) | `8892669e51aab4dc…` |

**Security note:** these are the versions from bookworm main (12.15), not from debian-security. They are only used by
headless Chromium against 127.0.0.1.

## Removing them again

```
rm -rf ~/.local/lib/pw-libs          # the unpacked Debian packages (17 MB)
rm -rf ~/.cache/ms-playwright        # Playwright browsers (278 MB)
rm -rf ~/.local/node-v24.22.1-linux-x64   # Node.js (208 MB), only if no longer needed for building
rm -rf web/node_modules              # npm dependencies (in the repo, gitignored)
```

Nothing else was changed: no profile files, no system paths.
