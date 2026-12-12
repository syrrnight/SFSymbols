// Release builds on Windows open no console window behind the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(feature = "desktop")]
mod desktop;
mod mcp;
#[cfg(feature = "desktop")]
mod theme;
#[cfg(feature = "desktop")]
mod update;
use night_icons::{Catalog, Style};

pub const BUILD_NUMBER: u32 = 2;
pub const RELEASE_CHANNEL: &str = "Stable";

/// A GUI-subsystem program has to join its parent's console to print to it.
/// Handles that were already redirected (pipes, files) are left as they are.
#[cfg(windows)]
fn attach_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    // SAFETY: no pointers; failure only means there is no parent console.
    unsafe {
        AttachConsole(u32::MAX);
    }
}

fn main() {
    #[cfg(windows)]
    if std::env::args().nth(1).is_some_and(|a| a != "--mcp") {
        attach_console();
    }
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--mcp") => {
            if let Err(e) = mcp::serve(std::io::stdin().lock(), std::io::stdout().lock()) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("--list") => {
            let c = Catalog::new();
            for i in c.search(&args.collect::<Vec<_>>().join(" "), 0) {
                println!("{}\t{}", c.icons[i].name, c.icons[i].category());
            }
        }
        Some("--svg") => {
            let c = Catalog::new();
            let id = args.next().unwrap_or_default();
            let Some(i) = c.find(&id) else {
                eprintln!("Unknown symbol");
                std::process::exit(2);
            };
            if i.restricted() {
                eprintln!("Restricted symbol: export unavailable");
                std::process::exit(2);
            }
            if let Some(g) = c.glyph(i, Style::default()) {
                println!("{}", g.svg(Style::default(), 128));
            }
        }
        Some("--version" | "-V") => println!(
            "SFSymbols {} (build {BUILD_NUMBER}, {RELEASE_CHANNEL})",
            env!("CARGO_PKG_VERSION")
        ),
        Some("--help" | "-h") => println!(
            "SFSymbols\n--list [query]\n--svg <symbol>\n--version\n--mcp (local stdio MCP server)\nNo arguments: desktop app"
        ),
        Some(a) => {
            eprintln!("Unknown argument: {a}");
            std::process::exit(2);
        }
        None => {
            #[cfg(feature = "desktop")]
            if let Err(e) = desktop::run() {
                eprintln!("{e}");
                std::process::exit(1);
            }
            #[cfg(not(feature = "desktop"))]
            eprintln!("Desktop feature disabled; try --help");
        }
    }
}
