//! ExaHome headless CLI server binary (Linux / macOS / Windows).

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let default_dir = exahome_core::cli::default_os_data_dir();
    exahome_core::cli::run_cli_with_args(args, default_dir);
}
