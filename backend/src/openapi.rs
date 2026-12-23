//! OpenAPI 3.1.0 specification and interactive Scalar API documentation UI.

use serde_json::{json, Value};

pub fn openapi_spec() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "ExaHome API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Local Smart-Home Command Center API — Pure-Rust Tuya IR/RF Controller, Smart Midea AC Encoder, Tunnel Secret Authentication, and Real-Time Access Logs.",
            "license": {
                "name": "MIT",
                "url": "https://opensource.org/licenses/MIT"
            }
        },
        "servers": [
            { "url": "/", "description": "Current ExaHome server (Local / LAN / Tunnel)" }
        ],
        "security": [
            { "bearerAuth": [] },
            { "secretHeader": [] },
            { "sessionCookie": [] }
        ],
        "tags": [
            { "name": "Auth & System", "description": "Health check, OpenAPI spec, and secret-based session login." },
            { "name": "Remotes & AC", "description": "Custom IR/RF/DP/Macro remotes, button press, UI state sync, and Smart Midea AC." },
            { "name": "Devices & Signals", "description": "LAN UDP scan, device management, raw DP, IR/RF learning & blasting, and Tuya Cloud key fetch." },
            { "name": "Security & Logs", "description": "Server port/proxy settings, API secret management, and real-time SSE access logs." }
        ],
        "components": {
            "securitySchemes": {
                "bearerAuth": {
                    "type": "http",
                    "scheme": "bearer",
                    "description": "Send `Authorization: Bearer exh_...`"
                },
                "secretHeader": {
                    "type": "apiKey",
                    "in": "header",
                    "name": "X-ExaHome-Secret",
                    "description": "Alternative secret header for scripts/webhooks."
                },
                "sessionCookie": {
                    "type": "apiKey",
                    "in": "cookie",
                    "name": "exahome_session",
                    "description": "HMAC-signed HttpOnly session cookie created by POST /api/v1/auth/login."
                }
            },
            "schemas": {
                "AcMideaRequest": {
                    "type": "object",
                    "properties": {
                        "power": { "type": "boolean", "example": true },
                        "temp": { "type": "integer", "minimum": 17, "maximum": 30, "example": 24 },
                        "mode": { "type": "string", "enum": ["cool", "auto", "dry", "fan", "heat"], "example": "cool" },
                        "fan": { "type": "string", "enum": ["auto", "low", "med", "high"], "example": "low" }
                    }
                },
                "CreateSecretRequest": {
                    "type": "object",
                    "required": ["name"],
                    "properties": {
                        "name": { "type": "string", "example": "HP Utama" },
                        "scope": { "type": "string", "enum": ["admin", "control", "readonly"], "default": "control" }
                    }
                }
            }
        },
        "paths": {
            "/api/v1/health": {
                "get": {
                    "tags": ["Auth & System"],
                    "summary": "Health check (public)",
                    "security": [],
                    "responses": { "200": { "description": "Server status and active port" } }
                }
            },
            "/api/v1/openapi.json": {
                "get": {
                    "tags": ["Auth & System"],
                    "summary": "OpenAPI 3.1.0 schema (public)",
                    "security": [],
                    "responses": { "200": { "description": "OpenAPI JSON document" } }
                }
            },
            "/api/v1/auth/status": {
                "get": {
                    "tags": ["Auth & System"],
                    "summary": "Check authentication status (public)",
                    "security": [],
                    "responses": { "200": { "description": "Auth state, scope, and require_secret flag" } }
                }
            },
            "/api/v1/auth/login": {
                "post": {
                    "tags": ["Auth & System"],
                    "summary": "Unlock web session with Access Secret (public)",
                    "security": [],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "required": ["secret"],
                                    "properties": { "secret": { "type": "string", "example": "exh_..." } }
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Sets HttpOnly exahome_session cookie" },
                        "401": { "description": "Invalid or revoked secret" },
                        "429": { "description": "Rate limited after 10 failures/min" }
                    }
                }
            },
            "/api/v1/auth/logout": {
                "post": {
                    "tags": ["Auth & System"],
                    "summary": "Clear session cookie",
                    "responses": { "200": { "description": "Logged out" } }
                }
            },
            "/api/v1/auth/setup": {
                "post": {
                    "tags": ["Auth & System"],
                    "summary": "First-time setup wizard (local/desktop only, optional Master PIN)",
                    "security": [],
                    "responses": { "200": { "description": "Setup completed" }, "403": { "description": "Already completed or remote origin" } }
                }
            },
            "/api/v1/auth/verify-pin": {
                "post": {
                    "tags": ["Auth & System"],
                    "summary": "Verify Master PIN for desktop app lock screen",
                    "responses": { "200": { "description": "PIN valid" }, "401": { "description": "Invalid PIN" } }
                }
            },
            "/api/v1/security/pin": {
                "put": {
                    "tags": ["Security & Logs"],
                    "summary": "Set, change, toggle desktop lock, or clear Master PIN (admin)",
                    "responses": { "200": { "description": "PIN settings updated" } }
                }
            },
            "/api/v1/state": {
                "get": {
                    "tags": ["Remotes & AC"],
                    "summary": "Fetch all devices, remotes, templates, layout, values, and active port info",
                    "responses": { "200": { "description": "Full ExaHome state" }, "401": { "description": "Unauthorized" } }
                }
            },
            "/api/v1/events": {
                "get": {
                    "tags": ["Remotes & AC"],
                    "summary": "Realtime multi-device state sync stream (SSE)",
                    "responses": { "200": { "description": "text/event-stream emitting snapshot, remote_state, remotes_changed, devices_changed" }, "401": { "description": "Unauthorized" } }
                }
            },
            "/api/v1/remotes/{id}/layout": {
                "put": {
                    "tags": ["Remotes & AC"],
                    "summary": "Reorder modular containers and button order (drag & drop)",
                    "responses": { "200": { "description": "Updated remote layout" } }
                }
            },
            "/api/v1/remotes": {
                "post": {
                    "tags": ["Remotes & AC"],
                    "summary": "Create a custom remote (optionally from template)",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "properties": {
                                        "name": { "type": "string", "example": "Kipas Kamar" },
                                        "icon": { "type": "string", "example": "🌀" },
                                        "template": { "type": "string", "enum": ["empty", "ac", "led", "fan", "tv", "audio", "air_purifier", "curtain", "rf_switch"] },
                                        "ac_protocol": { "type": "string", "enum": ["", "midea"] },
                                        "columns": { "type": "integer", "minimum": 1, "maximum": 6 },
                                        "device_id": { "type": "string" }
                                    }
                                }
                            }
                        }
                    },
                    "responses": { "201": { "description": "Remote created" } }
                }
            },
            "/api/v1/remotes/{id}": {
                "put": {
                    "tags": ["Remotes & AC"],
                    "summary": "Update remote metadata",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Updated" }, "404": { "description": "Not found" } }
                },
                "delete": {
                    "tags": ["Remotes & AC"],
                    "summary": "Delete remote",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Deleted" }, "404": { "description": "Not found" } }
                }
            },
            "/api/v1/remotes/{id}/state": {
                "put": {
                    "tags": ["Remotes & AC"],
                    "summary": "Manually sync remote UI state (never blasts IR/RF)",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "properties": {
                                        "power": { "type": "string", "enum": ["", "ON", "OFF"] },
                                        "mode": { "type": "string", "example": "Speed 2" },
                                        "button_id": { "type": "string" },
                                        "clear": { "type": "boolean" }
                                    }
                                }
                            }
                        }
                    },
                    "responses": { "200": { "description": "State updated" } }
                }
            },
            "/api/v1/remotes/{id}/ac-midea": {
                "post": {
                    "tags": ["Remotes & AC"],
                    "summary": "Send exact 48-bit Midea AC command (17°C–30°C ±1°C) and persist state",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/AcMideaRequest" }
                            }
                        }
                    },
                    "responses": { "200": { "description": "IR sent and AC state persisted" } }
                }
            },
            "/api/v1/remotes/{id}/buttons": {
                "post": {
                    "tags": ["Remotes & AC"],
                    "summary": "Add button to remote (IR, RF, DP, or Macro)",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "201": { "description": "Button created" } }
                }
            },
            "/api/v1/remotes/{id}/buttons/{btn_id}": {
                "put": {
                    "tags": ["Remotes & AC"],
                    "summary": "Update remote button",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "btn_id", "in": "path", "required": true, "schema": { "type": "string" } }
                    ],
                    "responses": { "200": { "description": "Button updated" } }
                },
                "delete": {
                    "tags": ["Remotes & AC"],
                    "summary": "Delete remote button",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "btn_id", "in": "path", "required": true, "schema": { "type": "string" } }
                    ],
                    "responses": { "200": { "description": "Button deleted" } }
                }
            },
            "/api/v1/remotes/{id}/buttons/{btn_id}/press": {
                "post": {
                    "tags": ["Remotes & AC"],
                    "summary": "Execute remote button (IR/RF blast, DP write, or Macro)",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "btn_id", "in": "path", "required": true, "schema": { "type": "string" } }
                    ],
                    "responses": { "200": { "description": "Executed & state recorded" } }
                }
            },
            "/api/v1/scan": {
                "post": {
                    "tags": ["Devices & Signals"],
                    "summary": "Scan LAN for Tuya UDP broadcasts (6666/6667/7000)",
                    "requestBody": {
                        "content": {
                            "application/json": {
                                "schema": { "type": "object", "properties": { "timeout": { "type": "number", "default": 6 } } }
                            }
                        }
                    },
                    "responses": { "200": { "description": "Discovered devices & updated store" } }
                }
            },
            "/api/v1/devices": {
                "post": {
                    "tags": ["Devices & Signals"],
                    "summary": "Create or upsert a Tuya device",
                    "responses": { "201": { "description": "Device saved" } }
                }
            },
            "/api/v1/devices/{id}": {
                "put": {
                    "tags": ["Devices & Signals"],
                    "summary": "Update device IP, name, local_key, or control_type",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Updated" } }
                },
                "delete": {
                    "tags": ["Devices & Signals"],
                    "summary": "Delete device",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Deleted" } }
                }
            },
            "/api/v1/devices/{id}/test": {
                "post": {
                    "tags": ["Devices & Signals"],
                    "summary": "Test local TCP 6668 connection and read live DPS",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Device DPS & latency" } }
                }
            },
            "/api/v1/devices/{id}/dp": {
                "post": {
                    "tags": ["Devices & Signals"],
                    "summary": "Send raw Tuya DP value",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "DP written" } }
                }
            },
            "/api/v1/devices/{id}/learn": {
                "post": {
                    "tags": ["Devices & Signals"],
                    "summary": "Enter IR study mode and capture Base64 code",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Captured IR code" } }
                }
            },
            "/api/v1/devices/{id}/send-ir": {
                "post": {
                    "tags": ["Devices & Signals"],
                    "summary": "Blast raw Base64 IR code",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "IR sent" } }
                }
            },
            "/api/v1/devices/{id}/learn-rf": {
                "post": {
                    "tags": ["Devices & Signals"],
                    "summary": "Enter RF study mode (Auto / 433 / 315 MHz, optional Short Study)",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Captured RF code" } }
                }
            },
            "/api/v1/devices/{id}/send-rf": {
                "post": {
                    "tags": ["Devices & Signals"],
                    "summary": "Transmit raw Base64 RF code",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "RF sent" } }
                }
            },
            "/api/v1/cloud/fetch-keys": {
                "post": {
                    "tags": ["Devices & Signals"],
                    "summary": "Optional one-time Tuya Cloud OpenAPI local_key pull",
                    "responses": { "200": { "description": "Merged cloud devices & keys" } }
                }
            },
            "/api/v1/export": {
                "get": {
                    "tags": ["Remotes & AC"],
                    "summary": "Export remotes backup JSON",
                    "responses": { "200": { "description": "Backup JSON" } }
                }
            },
            "/api/v1/import": {
                "post": {
                    "tags": ["Remotes & AC"],
                    "summary": "Import remotes backup JSON",
                    "responses": { "200": { "description": "Imported" } }
                }
            },
            "/api/v1/server/settings": {
                "get": {
                    "tags": ["Security & Logs"],
                    "summary": "Get HTTP server & proxy security settings (admin)",
                    "responses": { "200": { "description": "Server settings" } }
                },
                "put": {
                    "tags": ["Security & Logs"],
                    "summary": "Update HTTP server & proxy security settings (admin)",
                    "responses": { "200": { "description": "Updated settings" } }
                }
            },
            "/api/v1/secrets": {
                "get": {
                    "tags": ["Security & Logs"],
                    "summary": "List API secrets (admin, hashed — never exposes plaintext)",
                    "responses": { "200": { "description": "Secret metadata list" } }
                },
                "post": {
                    "tags": ["Security & Logs"],
                    "summary": "Create new Access Secret (admin, returns plaintext once)",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/CreateSecretRequest" }
                            }
                        }
                    },
                    "responses": { "201": { "description": "Created secret + one-time plain_secret" } }
                }
            },
            "/api/v1/secrets/{id}": {
                "delete": {
                    "tags": ["Security & Logs"],
                    "summary": "Revoke an Access Secret immediately (admin)",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Revoked" } }
                }
            },
            "/api/v1/logs": {
                "get": {
                    "tags": ["Security & Logs"],
                    "summary": "Query SQLite access & audit logs with filters (admin)",
                    "parameters": [
                        { "name": "limit", "in": "query", "schema": { "type": "integer", "default": 120 } },
                        { "name": "status", "in": "query", "schema": { "type": "string" } },
                        { "name": "search", "in": "query", "schema": { "type": "string" } }
                    ],
                    "responses": { "200": { "description": "Logs + aggregate stats" } }
                },
                "delete": {
                    "tags": ["Security & Logs"],
                    "summary": "Clear all access logs (admin)",
                    "responses": { "200": { "description": "Cleared" } }
                }
            },
            "/api/v1/logs/stream": {
                "get": {
                    "tags": ["Security & Logs"],
                    "summary": "Live SSE stream of incoming access logs (admin)",
                    "responses": { "200": { "description": "text/event-stream" } }
                }
            }
        }
    })
}

pub fn scalar_docs_html() -> &'static str {
    r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>ExaHome API Reference</title>
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <style>
      body { margin: 0; background: #0b0f17; }
    </style>
  </head>
  <body>
    <script
      id="api-reference"
      data-url="/api/v1/openapi.json"
      data-configuration='{"theme":"deepSpace","layout":"modern","defaultHttpClient":{"targetKey":"shell","clientKey":"curl"}}'
    ></script>
    <script src="https://cdn.jsdelivr.net/npm/@scalar/api-reference"></script>
  </body>
</html>
"#
}
