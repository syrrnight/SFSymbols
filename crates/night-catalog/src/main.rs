#[cfg(feature = "desktop")]
mod desktop;
mod mcp;
use night_icons::{Catalog, Style};
fn main() {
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
        Some("--help" | "-h") => println!(
            "SFSymbols\n--list [query]\n--svg <symbol>\n--mcp (local stdio MCP server)\nNo arguments: desktop app"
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
