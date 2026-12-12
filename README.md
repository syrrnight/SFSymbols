<p align="center">
  <img src="crates/night-catalog/assets/app-icon.png" width="112" height="112" alt="SFSymbols app icon">
</p>

# SFSymbols

**By night**

A dark, local desktop catalog for browsing SF Symbols, previewing rendering styles, and exploring symbol animations.

## Features

- Always-dark interface with a toggle for native operating-system window controls.
- Search 8,526 bundled symbols by name or keyword.
- Browse categories, keep favorites, and inspect variants.
- Adjust weight, scale, tint, palette, and rendering mode.
- Preview motion in Animation Studio and copy Rust animation code.
- Copy symbol names and SVG output for unrestricted symbols.
- Connect MCP clients to the local catalog over standard input and output.
- Keyboard: Ctrl/⌘+F search, arrows to move, Enter to animate, Space to play, Ctrl/⌘+D favorite.
- Check for updates from Settings. The app goes online only when you ask.

## Build

Install Rust and the platform’s native build tools, then run:

```sh
cargo build --release -p night-catalog
```

On Windows, `compile.bat` builds the release executable and copies it to `dist/SFSymbols.exe`.

Run the desktop app with no arguments. The command-line interface also supports:

```sh
sfsymbols --help
sfsymbols --list heart
sfsymbols --svg heart.fill
sfsymbols --mcp
```

Installers are available on the [GitHub Releases page](https://github.com/syrrnight/SFSymbols/releases).

## MCP

Open **Settings → MCP server** in the app and choose **Copy MCP configuration**. The configuration points to the exact executable currently running and starts it with `--mcp`. It uses local stdio transport and opens no network port, so it does not need to scan the operating system for the app.

The server provides `find_icons`, `inspect_icon`, and `list_categories` tools. Restricted symbols return metadata without SVG data.

## Data and attribution

Catalog metadata and outline data are bundled with the app, so browsing works offline. The app is an independent project and is not affiliated with or endorsed by Apple. SF Symbols and related Apple marks and assets remain subject to Apple’s terms.
