# Changelog

All notable changes to **ExaHome** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.3.0] - 2026-12-23

### Added
- **Per-Button Real State & Value Tracking**: Each button now supports configurable real-state behavior (`toggle`, `cycle`, `value`, `step`, `none`), `state_key`, `state_label`, `state_default`, `state_options`, `state_min`/`max`/`step`/`unit`, and grid `span` (`1`/`2`) — automatically inferred for legacy buttons (`AI`, `LED`, `Swing`, `Suhu +/-`, `Terang +/-`, `Warm/Cool/Merah/...`, `Speed +/-`, `Vol +/-`, `Mode`, `Fan`, `Timer`, `Buka/Tutup/Stop`).
- **9 Universal Appliance Templates**: Added ready-to-use templates for `ac` (Smart Midea + Swing/LED/AI/Sleep/Turbo), `led` (RGB Strip + Brightness + Colors), `fan`, `tv`, `audio`, `air_purifier`, `curtain`, `rf_switch` (4 independent channels), and `empty`, plus 1-click button state presets inside the Edit Button modal.
- **Drag & Drop Modular Remote Layout**: Reorderable containers (`status`, `ac`, `buttons`, `history`) and draggable button cards via `PUT /api/v1/remotes/{id}/layout`, persisted to `store.json` and mirrored across all devices.
- **Live Status Container & Reset to Default**: Displays real values for Power, AC temperature/mode/fan, and every tracked indicator (`AI: ON/OFF`, `LED: ON/OFF`, `Swing: ON/OFF`, lamp color, brightness, speed, volume, etc.) with dynamic Sync UI controls and 1-click **Reset ke Default**.
- **Realtime Multi-Device Sync (SSE)**: Added `GET /api/v1/events` emitting immediate `snapshot` plus live `remote_state`, `remotes_changed`, and `devices_changed` events across Desktop, Web, and Portfolio v2 PWA clients using `fetch()` `ReadableStream` SSE with Cloudflare-friendly anti-buffering headers.

## [2.2.5] - 2026-12-23

### Security
- **Disable Master PIN on Web / Tunnel Login**: `POST /api/v1/auth/login` now strictly requires a high-entropy **Access Secret (`exh_...`)** and rejects Master PIN submissions (`401`). Removed the legacy `"__pin__"` session cookie branch from `auth.rs` and `api_auth_setup` so Master PIN is strictly confined to the local Desktop app lock screen (`/api/v1/auth/verify-pin`).
- **Clearer UI & API Copy**: Updated `Unlock.tsx`, `Setup.tsx`, `Security.tsx`, and `docs/API.md` to clarify that Master PIN only locks the local Desktop window while web/tunnel access requires an Access Secret.

## [2.2.4] - 2026-12-22

### Fixed
- **Pinned Desktop Sidebar**: Locked the shell and sidebar height to the viewport (`lg:h-dvh lg:overflow-hidden` with independently scrolling main content) so the bottom server status, **Scan LAN**, **Light/Dark**, and **Lock** controls never disappear off-screen on tall pages like **Tunnel & Security**.
- **Security Grid & `InputNumber` Overflow**: Added `min-w-0`, full-width `.p-inputnumber` sizing, `overflow-wrap: anywhere` on `.p-message` (for long OS data paths), and horizontal wrapper scrolling on `.p-datatable`.
- **Mobile Header Lock Button**: Exposed the Desktop Lock button inside the compact header on narrow windows.

## [2.2.3] - 2026-12-22

### Fixed
- **Persistent Machine `internal_token` Across Desktop & CLI**: Stored `internal_token` inside SQLite `meta` (`exahome.db`) and shared it across both `ExaHome.app`/`ExaHome.exe` and `exahome serve` / `exahome-server`, preventing `401 Akses ditolak: Secret ExaHome tidak valid atau belum diisi.` when opening a second desktop window while another instance or CLI server is already listening on port `5050`.
- **Local Desktop PIN Verification**: Added `/api/v1/auth/verify-pin` to `is_public_api` with a strict `is_direct_local_request` guard (`403` for proxied/tunnel requests), ensuring unlocking the desktop screen with Master PIN never fails with a secret error.

## [2.2.2] - 2026-12-22

### Fixed
- **Password & `IconField` Icon Alignment**: Replaced stacked `top: 50%` + `margin-top` / `translateY` positioning on `.p-input-icon` with full-height flex-centered slots (`top: 0; bottom: 0; display: inline-flex; align-items: center; justify-content: center;`) so password eye icons and input icons stay perfectly centered.
- **`Dropdown` Nested Border**: Removed duplicate inner border and background on `.p-dropdown .p-dropdown-label.p-inputtext`.
- **`Button` Icon Spacing & Icon-Only Centering**: Zeroed out redundant `.p-button-icon-left`/`.p-button-icon-right` margins (avoiding double spacing with `gap: 0.5rem`) and added square centering for `.p-button-icon-only` buttons.
- **Logs Search Input**: Wrapped search field in PrimeReact's official `<IconField>` + `<InputIcon>` with a search icon.

## [2.2.1] - 2026-12-22

### Fixed
- **PrimeReact v10 `@layer` Cascade Order**: Moved PrimeReact & PrimeIcons CSS imports into `index.css` with explicit `@layer theme, base, primereact, components, utilities;` ordering so Tailwind v4 Preflight no longer overrides PrimeReact component styles.
- **`InputSwitch` Toggle Alignment**: Replaced PrimeReact's `margin-top` knob centering with explicit `top`/`left` positioning and `flex-shrink: 0` so toggles stay pixel-aligned inside flex rows.
- **Button Focus Ring Contrast**: Replaced the hard-coded dark `#1c2127` button focus ring from `lara-dark-cyan` with a theme-aware `:focus-visible` ring that looks clean in both dark and light modes.

## [2.2.0] - 2026-12-22

### Fixed
- **PrimeReact v10 Styling**: Loaded `lara-dark-cyan` theme CSS and `primereact.min.css` directly (removing the incompatible v11 Aura preset object), fixing unstyled inputs, password eye icon alignment, buttons, dialogs, and tables across both dark & light themes.
- **Tauri Desktop CORS / Unlock Loop**: Replaced `Access-Control-Allow-Origin: *` with `AllowOrigin::mirror_request()` + explicit headers and `allow_credentials(true)`, and set `credentials: 'omit'` for desktop IPC internal-token requests so `ExaHome.app` / `ExaHome.exe` opens straight to the dashboard instead of looping back to `/unlock`.

### Added
- **Unified Desktop + CLI Binary (`exahome`)**: Installing the Desktop app now includes the full CLI (`exahome serve`, `exahome secret create/list/revoke`, `exahome scan`) sharing the exact same OS data directory (`~/Library/Application Support/com.exa31.exahome`, `%APPDATA%\com.exa31.exahome`, or `~/.local/share/com.exa31.exahome`) — with automatic headless CLI fallback on Linux servers without `DISPLAY`/`WAYLAND_DISPLAY`.

## [2.1.0] - 2026-12-22

### Added
- **First-Time Setup Wizard (`/setup`)**: Optional **Master PIN** setup (4–32 characters, salted SHA-256) on fresh local/desktop installs — safely blocked from proxied remote/tunnel requests (`CF-Connecting-IP` / `X-Forwarded-For`).
- **Optional Desktop App Lock**: Lock the Tauri desktop window on open (and via the sidebar lock button) with your Master PIN while keeping the embedded HTTP server & tunnel online 24/7.
- **Auto-Scan LAN on First Open**: Automatically triggers a 6s Tuya UDP LAN scan once when opening Remotes with no devices configured yet.
- **Local Key Onboarding Banner & 3-Step Cloud Guide**: Shows a direct reminder banner on Remotes when `local_key` is missing (`?setup=key`) and includes concise `iot.tuya.com` setup instructions inside the Devices modal.
- **Master PIN Management & `/docs` Shortcut**: Added a PIN & Desktop Lock card and direct `/docs` link on the **Tunnel & Security** page.

### Changed
- `POST /api/v1/auth/login` now accepts either an Access Secret (`exh_...`) or the Master PIN.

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
