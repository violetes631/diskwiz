# DiskWiz

Fast disk cleaner and [WizTree](https://diskanalyzer.com/)-style disk usage analyzer
for Linux and Windows (macOS best-effort). Built with Rust, GTK4 and libadwaita.

[Russian / Русский](README.ru.md)

## Features

### Disk analyzer
- Multi-threaded directory scanner (~260k files / 210 GiB in ~0.2 s on a warm NVMe).
- Uses allocated block sizes (like `du`), counts hard links once on Unix, respects mount boundaries and btrfs subvolumes.
- Expandable folder tree with size, percentage of parent, and file counts.
- Interactive squarified treemap colored by file type (click to zoom in, hover for details).
- "Biggest files" view, cancellation at any time, and read-only mounting of unmounted partitions via udisks (Linux).

### Cleaner
Shows estimated reclaimable space before cleaning:

| Item | Linux | Windows | macOS |
|---|---|---|---|
| Browser caches (Chrome, Firefox, Edge, Brave, Opera, Vivaldi, Yandex, Zen) | yes | yes | yes |
| Apps & messengers (Discord, Telegram, Spotify, Teams, Slack, VS Code, Flatpak) | yes | yes | yes |
| Gaming & GPU shaders (Steam, Epic, Battle.net, Riot, DirectX, NVIDIA, AMD, Mesa) | yes | yes | - |
| Developer caches (pip, npm, cargo, yarn, go-build, NuGet, JetBrains, Xcode) | yes | yes | yes |
| Trash / Recycle Bin | yes | yes | yes |
| Temporary files, thumbnail cache | yes (in apps) | yes | - |
| Package manager cache | dnf, apt, pacman, zypper | Windows Update, Delivery Optimization | Homebrew |
| Old kernels / unused packages | dnf, apt, pacman | - | - |
| systemd journal, crash dumps, system logs | yes | yes (WER, CBS, Minidump) | - |
| Flatpak runtimes, snap revisions | yes | - | - |
| Component store (DISM) | - | yes | - |

Administrator items are grouped separately and run via **polkit** (Linux), **UAC** (Windows),
or an admin prompt (macOS); the GUI itself never runs as root. Only items relevant to the
current system are shown.

UI languages: English and Russian (auto-detected from locale, override with `DISKWIZ_LANG=en|ru`).

## Install

### From source

Requires Rust >= 1.88, GTK >= 4.12, libadwaita >= 1.5.

```sh
# Fedora
sudo dnf install gtk4-devel libadwaita-devel
# Debian / Ubuntu
sudo apt install libgtk-4-dev libadwaita-1-dev pkg-config
# Arch
sudo pacman -S gtk4 libadwaita

git clone https://github.com/violetes631/diskwiz && cd diskwiz
make && sudo make install             # or: make install PREFIX=$HOME/.local
```

### Windows

Grab the zip from Releases and run `diskwiz.exe`. To build from source, install
[MSYS2](https://www.msys2.org/) and run in the UCRT64 shell:

```sh
pacman -S mingw-w64-ucrt-x86_64-{gtk4,libadwaita,pkgconf,rust,gcc}
cargo build --release
```

### CLI only (no GTK)

```sh
cargo build --release --no-default-features
```

## CLI usage

```text
diskwiz                                      start the GUI
diskwiz scan [PATH] [--top N] [--threads N]  biggest folders and files under PATH
diskwiz list                                 list cleanup items and sizes
diskwiz clean ID... | --all                  run cleanup items
```

## Extra cache paths

You can add custom cache directories in `~/.config/diskwiz/caches.txt`
(`%APPDATA%\diskwiz\caches.txt` on Windows), one per line:

```text
# relative paths are resolved under ~/.cache (%LOCALAPPDATA% on Windows)
beamng-earth
# ~/ expands to home; absolute paths also work
~/Games/shader-cache
```

Paths that point to a filesystem root, home directory, or contain `..` are ignored.

## Safety

DiskWiz only targets caches, trash, temp files, package downloads, unused runtimes,
disabled snap revisions, and old kernels (keeping the running kernel plus one spare).
User settings, browser profiles, documents, and games are not touched.

## Development

```sh
cargo test                       # unit + CLI + i18n tests (with GUI)
cargo test --no-default-features # core only, no GTK
```

Source layout:
- `src/scan.rs` - multi-threaded scanner
- `src/treemap.rs` - squarified treemap layout
- `src/cleaners/` - per-OS cleanup items
- `src/platform/` - OS-specific helpers
- `src/gui/` - GTK4 / libadwaita UI
- `src/i18n/` - translations

Notes:
- To add a cleanup item: add a `CleanItem` in `src/cleaners/<os>.rs` and add its strings to `src/i18n/ru.rs`.
- To add a language: add `src/i18n/xx.rs` and register it in `src/i18n.rs` (`cargo test` will report missing keys).
- Windows and macOS code is built and tested in CI, but gets less real-world testing than Linux.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
