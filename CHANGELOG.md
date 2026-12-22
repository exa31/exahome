# Changelog

All notable changes to **ExaHome** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.0] - 2026-12-22

### Added
- **Pure-Rust Backend (`exahome-core`) & Headless CLI (`exahome-server`)** for Linux, macOS, and Windows with embedded React UI (`--features embed-ui`, single ~11 MB binary).
- **Tauri v2 Desktop App (`exahome`)** with System Tray support (closing the window hides to tray so the local server & tunnel remain active 24/7).
- **Modern Branded UI (`frontend/`)** built on React 19, TypeScript, Tailwind CSS v4, PrimeReact Aura Theme, and Zustand (scaffolded with `@exa31/create-stack`).
- **Pure-Rust Tuya Engine**: UDP LAN discovery (`6666`/`6667`/`7000`), TCP `6668` control, IR learn/send, RF learn/send (`Auto`/`433`/`315 MHz` + Short Study), raw DP inspector, and optional one-time Tuya Cloud OpenAPI key fetcher.
- **Smart Midea 48-bit AC Controller**: exact ±1°C temperature control (`17°C–30°C`), modes (`Cool`, `Auto`, `Dry`, `Fan`), fan speeds (`Auto`, `Low`, `Med`, `High`), and synced ON/OFF state.
- **Tunnel Security & Real-Time Audit Logs**: SHA-256 hashed multi-secret API keys (`admin` / `control` / `readonly`), instant revoke, HMAC-signed `HttpOnly` session cookies, per-IP rate limiting (`429`), Cloudflare real-IP (`CF-Connecting-IP` / `CF-IPCountry`), embedded SQLite (`data/exahome.db`), and live SSE log stream.
- **Persistent Remote State & Manual Sync UI**: tracks last pressed button, power state, mode label, timestamp, and recent history in `data/store.json`.
- **Interactive API Docs**: OpenAPI 3.1.0 schema (`/api/v1/openapi.json`), Scalar UI (`/docs`), and Markdown reference (`docs/API.md`).
- **Deployment & CI/CD**: systemd unit (`deploy/exahome.service`), multi-stage `deploy/Dockerfile`, and GitHub Actions multi-platform release workflow (`.github/workflows/release.yml`).
