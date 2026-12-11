# Building SFSymbols 1.0.0 (build 1)

## Locally
```sh
cargo test --locked --release
cargo build --locked --release -p night-catalog
```
Installers, after a release build for the matching target:
- Windows: `ISCC.exe packaging\windows.iss` (needs both the x64 and ARM64 MSVC builds)
- Linux: `packaging/linux.sh 1.0.0`
- macOS: `packaging/macos.sh 1.0.0 <rust-target> <AppleSilicon-arm64|Intel-x64>`

## In CI
Pushing a `release/**` branch runs `.github/workflows/release.yml`, which tests,
builds the four installers and attaches them with `SHA256SUMS.txt` to a **draft** release.

Both macOS DMGs build on `macos-15-intel`, because `macos-15` (Apple Silicon) jobs were never
given a runner. The Apple Silicon app is therefore only checked to contain an arm64 binary and
is not launched in CI; run it on an Apple Silicon Mac before publishing, or move its `runner`
back to `macos-15` in the workflow when those runners are available.

## Versions
`Cargo.toml` is the source. For a new version also change `VERSION` in the workflow.
The build number is `BUILD_NUMBER` in `main.rs`, `Build` in `windows.iss`,
`CFBundleVersion` in `macos.sh` and the `.1` in `build.rs`.

## Signing
No signing credentials are used. Windows installers are unsigned. The macOS apps
are ad-hoc signed and not notarized, so Gatekeeper asks before first launch.

## Updates
Settings → Updates checks GitHub releases when asked. It cannot see drafts unless
`SFSYMBOLS_GITHUB_TOKEN` holds a token with write access to the repository.
Treat that token like a password.

## Licensing
SF Symbols are Apple's and are not licensed for use on non-Apple platforms or for
redistribution. Keep builds that include them private.
