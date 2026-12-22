//! ExaHome v2 headless CLI server (Linux / macOS / Windows).

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use exahome_core::tuya::lan;
use exahome_core::{AppState, Db, ServerHandle, Store};

#[derive(Parser)]
#[command(
    name = "exahome-server",
    version = "2.1.0",
    about = "ExaHome — Local Smart-Home Command Center (Headless Server & CLI)"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Jalankan HTTP server & web UI (default)
    Serve {
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        port: Option<u16>,
        #[arg(long, default_value = "./data")]
        data_dir: PathBuf,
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
        #[arg(long, default_value = "./data")]
        data_dir: PathBuf,
    },
    /// Daftar semua Access Secret
    List {
        #[arg(long, default_value = "./data")]
        data_dir: PathBuf,
    },
    /// Cabut (revoke) Access Secret berdasarkan ID
    Revoke {
        id: String,
        #[arg(long, default_value = "./data")]
        data_dir: PathBuf,
    },
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    let cmd = cli.command.unwrap_or(Commands::Serve {
        host: None,
        port: None,
        data_dir: PathBuf::from("./data"),
        static_dir: None,
    });

    match cmd {
        Commands::Serve {
            host,
            port,
            data_dir,
            static_dir,
        } => {
            let store = Store::open(&data_dir).expect("Gagal membuka store.json");
            let (db, initial_secret) = Db::open(&data_dir).expect("Gagal membuka exahome.db");
            let settings = db.get_settings();
            let bind_host = host.unwrap_or(settings.bind_host);
            let bind_port = port.unwrap_or(settings.port);

            let resolved_static = static_dir.or_else(|| {
                let candidate = PathBuf::from("./frontend/dist");
                candidate.is_dir().then_some(candidate)
            });

            let state = AppState::new(store, db, String::new(), resolved_static);
            let handle = ServerHandle::new(state);
            handle
                .start(&bind_host, bind_port)
                .expect("Gagal menyalakan server HTTP");

            let lan_ip = lan::get_lan_ip();
            println!("======================================================");
            println!("  ExaHome v2 — Local Smart-Home Command Center");
            println!("  Lokal   : http://127.0.0.1:{bind_port}");
            println!("  LAN/HP  : http://{lan_ip}:{bind_port}");
            println!("  Data    : {}", data_dir.display());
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
                let (db, _) = Db::open(&data_dir).expect("Gagal membuka exahome.db");
                let (meta, raw) = db.create_secret(&name, &scope).expect("Gagal membuat secret");
                println!("Secret dibuat:");
                println!("  ID     : {}", meta.id);
                println!("  Nama   : {}", meta.name);
                println!("  Scope  : {}", meta.scope);
                println!("  SECRET : {raw}  (simpan sekarang, tidak ditampilkan lagi)");
            }
            SecretCommands::List { data_dir } => {
                let (db, _) = Db::open(&data_dir).expect("Gagal membuka exahome.db");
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
                let (db, _) = Db::open(&data_dir).expect("Gagal membuka exahome.db");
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
