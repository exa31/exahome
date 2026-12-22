<p align="center">
  <img src="frontend/public/logo.svg" alt="ExaHome Logo" width="96" height="96" />
</p>

<h1 align="center">ExaHome</h1>

<p align="center">
  <strong>Local Smart-Home Command Center</strong><br />
  Pure-Rust Tuya IR/RF Controller • Smart Midea AC (17°C–30°C ±1°C) • Tauri v2 Desktop • Linux/macOS/Windows CLI • Tunnel Auth & Live Audit Logs
</p>

<p align="center">
  <a href="https://github.com/exa31/exahome/releases"><img src="https://img.shields.io/badge/version-v2.2.0-06b6d4?style=flat-square" alt="Version v2.2.0" /></a>
  <img src="https://img.shields.io/badge/rust-axum%20%2B%20tauri%20v2-10b981?style=flat-square" alt="Rust Axum + Tauri v2" />
  <img src="https://img.shields.io/badge/frontend-react%2019%20%2B%20primereact-22d3ee?style=flat-square" alt="React 19 + PrimeReact" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-64748b?style=flat-square" alt="MIT License" /></a>
</p>

---

## ✨ Fitur Utama

- **100% Kontrol Lokal (Pure Rust)** — Tidak butuh Python, Docker, atau PostgreSQL di PC server:
  - Discovery UDP LAN Tuya (`6666` v3.1, `6667` v3.3/3.4 ECB, `7000` v3.5 GCM)
  - Komunikasi lokal TCP `6668` untuk IR & RF (**Auto / 433 MHz / 315 MHz**, termasuk *Short Study*)
  - Smart **Midea 48-bit AC Controller** (naik/turun tepat **1°C** 17°C–30°C, Mode `Cool/Auto/Dry/Fan`, Fan `Auto/Low/Med/High`, ON/OFF sinkron)
  - Penarik `local_key` opsional 1x dari Tuya Cloud OpenAPI
- **Multi-Platform Deployment**:
  - **Windows / macOS Desktop App (Tauri v2)** dengan **System Tray** (tutup window = tetap hidup di background 24/7)
  - **Headless CLI Server (`exahome-server`, ~11 MB)** dengan UI React sudah **ter-embed** di dalam binary (siap untuk Linux, macOS, dan Windows Server)
  - File konfigurasi portable **JSON + SQLite** (`data/store.json` + `data/exahome.db`) — gampang dipindah antar PC
- **Siap Di-Tunnel Secara Aman (Cloudflare Tunnel / Tailscale)**:
  - Verifikasi **Access Secrets / API Keys** (disimpan sebagai hash **SHA-256**, multi-key, scope `admin`/`control`/`readonly`, revoke instan)
  - Dukungan `Authorization: Bearer`, `X-ExaHome-Secret`, dan halaman **Unlock** (cookie `HttpOnly; SameSite=Lax`)
  - Tidak pernah mem-bypass `127.0.0.1` secara buta — aman di belakang `cloudflared`
  - **Rate Limiting** anti brute-force (`429 Too Many Requests`)
  - **Real-Time Access & Audit Logs** (SQLite + live SSE stream) lengkap dengan real IP (`CF-Connecting-IP` / `X-Forwarded-For` + negara `CF-IPCountry`)
- **Interactive API Docs**: OpenAPI 3.1.0 di `/api/v1/openapi.json` & Scalar UI di `/docs` (lihat [docs/API.md](docs/API.md))
- **Modern UI** (*Obsidian Control Room*): React 19 + TypeScript + Tailwind CSS v4 + PrimeReact Aura Theme, dark/light mode, Skeleton loaders.

---

## 🏗️ Arsitektur

```text
exahome/
├── backend/              # Rust crate `exahome-core` + CLI binary `exahome-server`
├── src-tauri/            # Tauri v2 Desktop App (Windows .exe / macOS .app + System Tray)
├── frontend/             # React 19 + Tailwind v4 + PrimeReact Aura (via @exa31/create-stack)
├── data/
│   └── store.example.json # Template konfigurasi (store.json & exahome.db di-gitignore)
├── deploy/
│   ├── exahome.service   # Systemd service untuk server Linux
│   └── Dockerfile        # Multi-stage container build
├── docs/API.md           # Dokumentasi REST API & contoh curl
└── .github/workflows/    # Auto-build & release Linux CLI, Windows .exe, & macOS .dmg
```

---

## 🚀 Quickstart

### A. Unified Binary (Desktop + CLI)

Satu binary **`exahome`** (`ExaHome.app` / `ExaHome.exe`) otomatis melayani **GUI + CLI** dan memakai folder data yang sama:
- Tanpa argumen (klik ikon aplikasi) → buka **Desktop GUI + System Tray + Embedded Server**.
- Dengan argumen di terminal → jalan langsung sebagai **CLI tanpa GUI**:
  ```bash
  exahome serve --host 0.0.0.0 --port 5050
  exahome secret create --name "HP Utama" --scope control
  exahome secret list
  exahome secret revoke <SECRET_ID>
  exahome scan --timeout 6
  ```
- Di **Linux headless server** (tanpa `DISPLAY`/`WAYLAND_DISPLAY`), `exahome` otomatis fallback ke mode CLI `serve` (dan tetap tersedia binary ringan `exahome-server` ~11 MB tanpa GTK/WebView).

### B. Desktop App (Windows `.exe` / macOS `.app`)

```bash
npm install
npm --prefix frontend install

# Development
npm run dev:desktop

# Build installer (.exe / .dmg)
npm run build:desktop
```

### C. Linux Systemd / Docker

```bash
# Docker
docker build -f deploy/Dockerfile -t exahome:2.0.0 .
docker run -d --name exahome --network host -v $(pwd)/data:/data exahome:2.0.0

# Systemd
sudo cp target/release/exahome-server /opt/exahome/
sudo cp deploy/exahome.service /etc/systemd/system/
sudo systemctl enable --now exahome
```

---

## 🔒 Publish Aman Lewat Cloudflare Tunnel

```bash
cloudflared tunnel --url http://127.0.0.1:5050
```

Pastikan **Wajib Verifikasi Secret** dan **Trust Proxy Headers** aktif di halaman **Tunnel & Security**. Semua hit dari luar (termasuk yang ditolak `401`/`429`) akan muncul langsung secara live di halaman **Access Logs**.

---

## 📚 Dokumentasi & Versioning

- **API Reference**: [docs/API.md](docs/API.md) atau buka `/docs` saat server aktif
- **Changelog & SemVer**: [CHANGELOG.md](CHANGELOG.md)
- Repository ini mengikuti **Semantic Versioning** (`MAJOR.MINOR.PATCH`). Push tag `v*` otomatis memicu build & GitHub Release untuk **Linux**, **Windows**, dan **macOS**.

## 📄 License

[MIT](LICENSE) © 2026 [exa31](https://github.com/exa31)
