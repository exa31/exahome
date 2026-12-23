#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let raw_args: Vec<String> = std::env::args().collect();
    // Filter out macOS Finder/Spotlight `-psn_*` launch arguments so GUI launches stay GUI mode
    let filtered: Vec<String> = raw_args
        .into_iter()
        .enumerate()
        .filter(|(i, arg)| *i == 0 || !arg.starts_with("-psn_"))
        .map(|(_, arg)| arg)
        .collect();

    let start_minimized = filtered
        .iter()
        .skip(1)
        .any(|arg| arg == "--minimized" || arg == "--autostart");
    let cli_args: Vec<String> = filtered
        .into_iter()
        .enumerate()
        .filter(|(i, arg)| *i == 0 || (arg != "--minimized" && arg != "--autostart"))
        .map(|(_, arg)| arg)
        .collect();

    // If user passes CLI arguments (`serve`, `secret`, `scan`, `--help`, `--version`), run headless CLI
    if cli_args.len() > 1 {
        let data_dir = exahome_core::cli::default_os_data_dir();
        exahome_core::cli::run_cli_with_args(cli_args, data_dir);
        return;
    }

    // On Linux without a graphical display (e.g. headless SSH / server), auto-fallback to CLI `serve`
    #[cfg(target_os = "linux")]
    {
        let has_display = std::env::var("DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
        let has_wayland = std::env::var("WAYLAND_DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
        if !has_display && !has_wayland {
            let data_dir = exahome_core::cli::default_os_data_dir();
            let bin = cli_args.into_iter().next().unwrap_or_else(|| "exahome".to_string());
            exahome_core::cli::run_cli_with_args(vec![bin, "serve".to_string()], data_dir);
            return;
        }
    }

    exahome_desktop_lib::run(start_minimized)
}
