//! Reusable clap CLI runner shared by standalone `exahome-server` and unified `exahome` desktop binary.

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};

use crate::tuya::lan;
use crate::{AppState, Db, ServerHandle, Store};

pub const APP_IDENTIFIER: &str = "com.exa31.exahome";

/// Resolve the shared ExaHome data directory so Desktop GUI and CLI always see the exact same data.
/// Priority:
/// 1. Portable `data/store.json` next to the executable
/// 2. Repo/CWD `./data/store.json` (or parent `../data/store.json`)
/// 3. OS standard application data dir (`~/Library/Application Support/com.exa31.exahome`,
///    `%APPDATA%\com.exa31.exahome`, or `~/.local/share/com.exa31.exahome`)
pub fn default_os_data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let portable = exe_dir.join("data");
            if portable.join("store.json").exists() {
                return portable;
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let cwd_data = cwd.join("data");
        if cwd_data.join("store.json").exists() {
            return cwd_data;
        }
        if let Some(parent) = cwd.parent() {
            let parent_data = parent.join("data");
            if parent_data.join("store.json").exists() {
                return parent_data;
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_IDENTIFIER);
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join(APP_IDENTIFIER);
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join(APP_IDENTIFIER);
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(APP_IDENTIFIER);
        }
    }
    PathBuf::from("./data")
}

#[derive(Parser)]
#[command(
    name = "exahome",
    version = env!("CARGO_PKG_VERSION"),
    about = "ExaHome — Local Smart-Home Command Center (Desktop + Unified CLI Server)"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Jalankan headless HTTP server & web UI (default bila tanpa GUI)
    Serve {
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        data_dir: Option<PathBuf>,
        #[arg(long)]
        static_dir: Option<PathBuf>,
    },
    /// Kelola Access Secret untuk autentikasi tunnel
    Secret {
        #[command(subcommand)]
        action: SecretCommands,
    },
    /// Scan perangkat Tuya di jaringan LAN (UDP 6666/6667/7000)
    Scan {
        #[arg(long, default_value_t = 6.0)]
        timeout: f64,
    },
}

#[derive(Subcommand)]
enum SecretCommands {
    /// Buat Access Secret baru
    Create {
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "control")]
        scope: String,
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
    /// Daftar semua Access Secret
    List {
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
    /// Cabut (revoke) Access Secret berdasarkan ID
    Revoke {
        id: String,
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
}

pub fn run_cli_with_args(args: Vec<String>, fallback_data_dir: PathBuf) {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    let cli = Cli::parse_from(args);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed to create Tokio runtime");

    rt.block_on(execute(cli, fallback_data_dir));
}

fn resolve_dir(override_dir: Option<PathBuf>, fallback: &Path) -> PathBuf {
    override_dir.unwrap_or_else(|| fallback.to_path_buf())
}

async fn execute(cli: Cli, fallback_data_dir: PathBuf) {
    let cmd = cli.command.unwrap_or(Commands::Serve {
        host: None,
        port: None,
        data_dir: None,
        static_dir: None,
    });

    match cmd {
        Commands::Serve {
            host,
            port,
            data_dir,
            static_dir,
        } => {
            let dir = resolve_dir(data_dir, &fallback_data_dir);
            let store = Store::open(&dir).expect("Gagal membuka store.json");
            let (db, initial_secret) = Db::open(&dir).expect("Gagal membuka exahome.db");
            let settings = db.get_settings();
            let bind_host = host.unwrap_or(settings.bind_host);
            let bind_port = port.unwrap_or(settings.port);

            let resolved_static = static_dir.or_else(|| {
                let candidate = PathBuf::from("./frontend/dist");
                candidate.is_dir().then_some(candidate)
            });

            let internal_token = db.internal_token();
            let state = AppState::new(store, db, internal_token, resolved_static);
            let handle = ServerHandle::new(state);
            handle
                .start(&bind_host, bind_port)
                .expect("Gagal menyalakan server HTTP");

            let lan_ip = lan::get_lan_ip();
            println!("======================================================");
            println!(
                "  ExaHome v{} — Local Smart-Home Command Center",
                env!("CARGO_PKG_VERSION")
            );
            println!("  Lokal   : http://127.0.0.1:{bind_port}");
            println!("  LAN/HP  : http://{lan_ip}:{bind_port}");
            println!("  Docs    : http://127.0.0.1:{bind_port}/docs");
            println!("  Data    : {}", dir.display());
            if let Some(sec) = initial_secret {
                println!("------------------------------------------------------");
                println!("  FIRST BOOT — DEFAULT ADMIN SECRET (SIMPAN SEKARANG!):");
                println!("  {sec}");
            }
            println!("======================================================");

            tokio::signal::ctrl_c().await.ok();
            println!("\nMematikan ExaHome server...");
            handle.stop();
        }
        Commands::Secret { action } => match action {
            SecretCommands::Create {
                name,
                scope,
                data_dir,
            } => {
                let dir = resolve_dir(data_dir, &fallback_data_dir);
                let (db, _) = Db::open(&dir).expect("Gagal membuka exahome.db");
                let (meta, raw) = db.create_secret(&name, &scope).expect("Gagal membuat secret");
                println!("Secret dibuat (data: {}):", dir.display());
                println!("  ID     : {}", meta.id);
                println!("  Nama   : {}", meta.name);
                println!("  Scope  : {}", meta.scope);
                println!("  SECRET : {raw}  (simpan sekarang, tidak ditampilkan lagi)");
            }
            SecretCommands::List { data_dir } => {
                let dir = resolve_dir(data_dir, &fallback_data_dir);
                let (db, _) = Db::open(&dir).expect("Gagal membuka exahome.db");
                println!("Data: {}", dir.display());
                for s in db.list_secrets() {
                    let st = if s.revoked_at.is_some() {
                        "REVOKED"
                    } else {
                        "ACTIVE"
                    };
                    println!("{} | {:<8} | {:<7} | {} | {}", s.id, st, s.scope, s.prefix, s.name);
                }
            }
            SecretCommands::Revoke { id, data_dir } => {
                let dir = resolve_dir(data_dir, &fallback_data_dir);
                let (db, _) = Db::open(&dir).expect("Gagal membuka exahome.db");
                match db.revoke_secret(&id) {
                    Ok(true) => println!("Secret {id} berhasil dicabut."),
                    Ok(false) => {
                        eprintln!("Secret {id} tidak ditemukan atau sudah dicabut.");
                        std::process::exit(1);
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        std::process::exit(1);
                    }
                }
            }
        },
        Commands::Scan { timeout } => {
            println!("Memindai perangkat Tuya di LAN ({timeout:.1} dtk)...");
            let res = lan::scan_lan(timeout).await;
            println!("{}", serde_json::to_string_pretty(&res).unwrap());
        }
    }
}
