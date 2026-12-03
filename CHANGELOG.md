# Changelog

## 0.3.0 (2026-12-03)
- Expanded cleaners across Linux, Windows, and macOS:
  - Separate browser caches category (Chrome, Chromium, Firefox, Edge, Brave, Opera, Opera GX, Vivaldi, Yandex, Zen, LibreWolf, Waterfox, Thorium).
  - Apps and messengers: Discord (Stable, PTB, Canary, Vesktop, Vencord, ArmCord, Dorion), Telegram Desktop media/file caches, Spotify, Teams, Slack, Element, Zoom, VS Code, VSCodium, Obsidian, Flatpak app caches, Windows user crash dumps.
  - Gaming and GPU shader caches (Steam, Epic Games Launcher, Battle.net, Riot Client, EA App, Ubisoft Connect, Roblox, Heroic, Lutris, DirectX, NVIDIA, AMD, Intel, Mesa).
  - Developer tool caches (pip, uv, npm, yarn, pnpm, cargo crate archives, go-build, ccache, composer, NuGet, JetBrains, Xcode DerivedData).
  - Windows system logs and memory dumps (CBS logs, Minidump, MEMORY.DMP, LiveKernelReports).
- Improved Windows support: hidden console windows for helper commands (`CREATE_NO_WINDOW`), volume labels and filesystem names in disk list (`GetVolumeInformationW`), dynamic `%SystemDrive%` detection, OneDrive placeholder and NTFS compressed/sparse size handling (`GetCompressedFileSizeW`), safer Recycle Bin probing, and stopping BITS alongside `wuauserv` for Windows Update cleanup.
- Reliability and safety fixes:
  - Best-effort iterative directory removal (a locked file no longer aborts cleanup of sibling files) and iterative `path_size`.
  - Restricted `--out` in `--root` helper to Windows only with symlink check and unpredictable filenames.
  - Distinguished `PermissionDenied` (`None`) from empty (`0 B`) so unreadable administrator items are not auto-disabled.
  - Skipped Linux bind mounts without skipping disjoint btrfs subvolumes.
  - Accurate freed-space reporting across separate filesystems (e.g. dedicated `/home`) without double-counting btrfs subvolumes.
  - Fixed `dnf clean all` error reporting, included `/boot` files in old kernel size estimates, and made `journalctl` size parsing UTF-8 safe.
  - Checked execute permissions in `which()` on Unix.
- GUI and i18n improvements:
  - Added confirmation dialog before cleaning and preserved manual switch choices across rescans.
  - Disabled `use_markup` on `AdwActionRow` and `AdwToast` so `&` in labels renders properly.
  - Prevented concurrent scan races, enabled "Open in file manager" in the "Biggest files" tab, and ensured temporary mounts are unmounted on window close.
  - Added proper English and Russian pluralization (`tr_n!`) and CLI integration tests.

## 0.2.1 (2026-11-14)
- Hardened path-safety checks for top-level Windows directories (`C:\Windows`, `C:\Users`, `D:\Data`, etc.) and any parent of the home directory.
- Fixed Windows elevated cleanup when the user name or temp path contains spaces.
- `diskwiz scan` now rejects unknown flags and invalid `--top` / `--threads` values.
- Added AppStream metadata (`share/metainfo`) and installed it in `make install`.
- Added `SHA256SUMS` to releases; CI now checks `rustfmt`, `clippy`, desktop entry, AppStream metadata, and MSRV.
- Added `SECURITY.md`, `CONTRIBUTING.md`, issue templates, and Dependabot config.

## 0.2.0
- Renamed to DiskWiz and split into a GUI-free core library plus an optional GTK4 frontend (`gui` feature).
- Added Linux, Windows (drive letters, UAC, Windows cleaners), and best-effort macOS support.
- Runtime detection for dnf, apt, pacman, zypper, Flatpak, and snap.
- English and Russian UI with automated translation coverage tests.
- User-configurable extra cache paths via `caches.txt`.
- Replaced `df` subprocess calls with `statvfs`; switched GTK updates to `async-channel`.
- Added CLI subcommands: `scan`, `list`, `clean`.
- Added unit tests for scanner, treemap, parsers, and path-safety checks.
