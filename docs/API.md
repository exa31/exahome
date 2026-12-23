# ExaHome API Reference (`v2.2.0`)

Semua endpoint operasional berada di bawah prefix **`/api/v1`**.

> **Interactive API Docs**: Saat server berjalan, buka **`http://127.0.0.1:5050/docs`** (Scalar UI) atau ambil schema OpenAPI 3.1 mentah di **`/api/v1/openapi.json`**.

---

## 1. Autentikasi & Scope

Secara default (`require_secret: true`), semua endpoint `/api/v1/*` **wajib diverifikasi** (termasuk request dari `127.0.0.1` karena `cloudflared` meneruskan traffic lewat loopback).

| Metode Auth | Header / Cookie | Keterangan |
|---|---|---|
| Bearer Token *(Rekomendasi untuk script/webhook)* | `Authorization: Bearer exh_...` | Dibuat di UI **Tunnel & Security** atau CLI `exahome-server secret create` |
| Custom Header | `X-ExaHome-Secret: exh_...` | Alternatif header untuk shortcut/automation |
| Session Cookie *(Browser/HP)* | `exahome_session=<signed>` | Diset otomatis oleh `POST /api/v1/auth/login` (`HttpOnly; SameSite=Lax`, 30 hari) |

### Scope Izin

| Scope | Izin |
|---|---|
| `readonly` | Hanya `GET` (kecuali `/secrets` dan `/logs`) |
| `control` | Semua izin `readonly` + `POST .../press`, `POST .../ac-midea`, `PUT .../state`, `POST /auth/logout` |
| `admin` | Akses penuh (kelola devices, remotes, secret, pengaturan server, dan logs) |

### Rate Limit & Proxy IP
- Jika `trust_proxy_headers: true`, server membaca IP asli dari `CF-Connecting-IP` → `X-Forwarded-For` (hop pertama) → peer socket IP, serta negara dari `CF-IPCountry`.
- Percobaan secret salah ≥ **10 kali dalam 60 detik** dari IP yang sama akan diblokir sementara dengan **`429 Too Many Requests`**.
- **Semua hit** (sukses `200`, gagal `401`, forbidden `403`, maupun `429`) dicatat otomatis ke SQLite `data/exahome.db` dan di-stream live via SSE.

---

## 2. Daftar Endpoint

### Public (Tanpa Secret)

| Method | Path | Deskripsi |
|---|---|---|
| `GET` | `/api/v1/health` | Status server & port aktif |
| `GET` | `/api/v1/openapi.json` | Schema OpenAPI 3.1.0 |
| `GET` | `/docs` | Interactive API Reference (Scalar UI) |
| `GET` | `/api/v1/auth/status` | Cek status autentikasi saat ini |
| `POST` | `/api/v1/auth/setup` | First-time setup (hanya lokal `127.0.0.1`/desktop saat `needs_setup: true`, opsional atur Master PIN) |
| `POST` | `/api/v1/auth/login` | Login web/PWA/tunnel dengan `{ "secret": "exh_..." }` atau `{ "pin": "..." }` (set cookie `HttpOnly`; dilindungi lockout 5x gagal / 5 menit) |
| `POST` | `/api/v1/auth/logout` | Hapus session cookie |
| `POST` | `/api/v1/auth/verify-pin` | Verifikasi Master PIN untuk layar kunci desktop |

### Remotes, Tombol, Status & Smart AC Midea

| Method | Path | Deskripsi |
|---|---|---|
| `GET` | `/api/v1/state` | Ambil semua devices, remotes, templates, layout, values, LAN URL, dan port |
| `GET` | `/api/v1/events` | **Realtime SSE stream** (`snapshot`, `remote_state`, `remotes_changed`, `devices_changed`) untuk sinkron lintas perangkat |
| `POST` | `/api/v1/remotes` | Buat remote baru (`template`: `empty`, `ac`, `led`, `fan`, `tv`, `audio`, `air_purifier`, `curtain`, `rf_switch`) |
| `PUT` | `/api/v1/remotes/{id}` | Edit nama, ikon, kolom, `device_id`, `ac_protocol` (`""` / `"midea"`), catatan |
| `PUT` | `/api/v1/remotes/{id}/layout` | Simpan urutan container (`status`/`ac`/`buttons`/`history`) & urutan tombol (`button_order`) hasil drag & drop |
| `DELETE` | `/api/v1/remotes/{id}` | Hapus remote |
| `PUT` | `/api/v1/remotes/{id}/state` | Sync status UI manual **tanpa kirim IR/RF** (`{ power?, mode?, values?, ac?, button_id?, reset_defaults?, clear? }`) |
| `POST` | `/api/v1/remotes/{id}/ac-midea` | Kirim paket 48-bit AC Midea (`17–30°C ±1°C`) & simpan state |
| `POST` | `/api/v1/remotes/{id}/buttons` | Tambah tombol (`ir`, `rf`, `dp`, `macro`) |
| `PUT` | `/api/v1/remotes/{id}/buttons/{btn_id}` | Edit tombol |
| `DELETE` | `/api/v1/remotes/{id}/buttons/{btn_id}` | Hapus tombol |
| `POST` | `/api/v1/remotes/{id}/buttons/{btn_id}/press` | Eksekusi tombol (blast IR/RF, tulis DP, atau jalankan Macro) & catat riwayat |
| `GET` | `/api/v1/export` | Ekspor backup remotes JSON |
| `POST` | `/api/v1/import` | Impor backup remotes JSON (`{ remotes: [...], replace: false }`) |

### Devices, LAN Scan, IR / RF & Tuya Cloud

| Method | Path | Deskripsi |
|---|---|---|
| `POST` | `/api/v1/scan` | Scan broadcast UDP Tuya (`6666`/`6667`/`7000`), default `{ "timeout": 6 }` |
| `POST` | `/api/v1/devices` | Tambah/upsert device |
| `PUT` | `/api/v1/devices/{id}` | Edit device (IP, `local_key`, `version`, `control_type`) |
| `DELETE` | `/api/v1/devices/{id}` | Hapus device |
| `POST` | `/api/v1/devices/{id}/test` | Tes koneksi lokal TCP `6668` & baca DPS live |
| `POST` | `/api/v1/devices/{id}/dp` | Kirim raw DP (`{ dp_id, value }`) |
| `POST` | `/api/v1/devices/{id}/learn` | Masuk mode rekam IR (`{ timeout: 15, control_type?: 1|2 }`) |
| `POST` | `/api/v1/devices/{id}/send-ir` | Kirim raw Base64 IR (`{ code, repeat?: 1, delay_ms?: 150 }`) |
| `POST` | `/api/v1/devices/{id}/learn-rf` | Masuk mode rekam RF (`{ timeout: 15, freq: "0"|"433"|"315", short?: false }`) |
| `POST` | `/api/v1/devices/{id}/send-rf` | Kirim raw Base64 RF (`{ code, times?: 6 }`) |
| `POST` | `/api/v1/cloud/fetch-keys` | Tarik `local_key` opsional 1x dari Tuya OpenAPI (`{ region, api_key, api_secret }`) |

### Server Settings, Secrets & Access Logs (`admin`)

| Method | Path | Deskripsi |
|---|---|---|
| `GET` / `PUT` | `/api/v1/server/settings` | Baca/simpan `bind_host`, `port`, `require_secret`, `trust_proxy_headers`, `log_retention` |
| `PUT` | `/api/v1/security/pin` | Atur, ganti, toggle kunci desktop, atau hapus Master PIN (`{ pin?, desktop_lock_enabled?, clear? }`) |
| `GET` | `/api/v1/secrets` | Daftar metadata secret (hash SHA-256 tidak pernah diekspos) |
| `POST` | `/api/v1/secrets` | Buat secret baru (`{ name, scope }`) — plaintext hanya dikembalikan **1x** |
| `DELETE` | `/api/v1/secrets/{id}` | Revoke secret seketika |
| `GET` | `/api/v1/logs` | Ambil log (`?limit=120&status=UNAUTHORIZED&search=1.2.3.4`) + ringkasan `stats` |
| `DELETE` | `/api/v1/logs` | Bersihkan seluruh access logs |
| `GET` | `/api/v1/logs/stream` | Live SSE stream (`text/event-stream`) untuk setiap hit baru |

---

## 3. Contoh `curl` Siap Pakai

### Set Smart AC Midea ke Cool 24°C Low Fan
```bash
curl -X POST http://127.0.0.1:5050/api/v1/remotes/rem_example_ac/ac-midea \
  -H "Authorization: Bearer exh_SECRET_KAMU" \
  -H "Content-Type: application/json" \
  -d '{"power":true,"temp":24,"mode":"cool","fan":"low"}'
```

### Matikan AC Midea
```bash
curl -X POST http://127.0.0.1:5050/api/v1/remotes/rem_example_ac/ac-midea \
  -H "Authorization: Bearer exh_SECRET_KAMU" \
  -H "Content-Type: application/json" \
  -d '{"power":false}'
```

### Tekan Tombol Custom (IR / RF / DP / Macro)
```bash
curl -X POST http://127.0.0.1:5050/api/v1/remotes/<REMOTE_ID>/buttons/<BUTTON_ID>/press \
  -H "Authorization: Bearer exh_SECRET_KAMU"
```

### Pantau Log Akses Real-Time (SSE)
```bash
curl -N -H "Authorization: Bearer exh_SECRET_KAMU" \
  http://127.0.0.1:5050/api/v1/logs/stream
```
