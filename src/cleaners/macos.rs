//! macOS cleanup items (best-effort).

use std::path::PathBuf;

use super::common::{dedup_existing, electron_caches, existing_caches, telegram_caches};
use super::{CleanItem, remove_all};
use crate::i18n::tr;
use crate::util::{cache_dir, data_dir, home, list_dir, paths_size, run, which};

fn trash_paths() -> Vec<PathBuf> {
    list_dir(&home().join(".Trash"))
}

fn browser_caches() -> Vec<PathBuf> {
    let c = cache_dir();
    dedup_existing(
        ["Firefox", "Google/Chrome", "Microsoft Edge", "BraveSoftware", "Vivaldi", "com.operasoftware.Opera", "Yandex", "Zen"]
            .iter()
            .map(|n| c.join(n))
            .collect(),
    )
}

fn app_and_messenger_caches() -> Vec<PathBuf> {
    let mut v = existing_caches(&["com.spotify.client", "us.zoom.xos"]);
    let support = data_dir();
    for app in ["discord", "discordcanary", "discordptb", "vesktop", "Slack", "Element", "obsidian"] {
        v.extend(electron_caches(&support.join(app), &["Crashpad/reports"]));
    }
    for editor in ["Code", "VSCodium"] {
        v.extend(electron_caches(&support.join(editor), &["CachedData", "CachedExtensionVSIXs", "Crashpad/reports"]));
    }
    v.extend(telegram_caches(&support.join("Telegram Desktop")));
    dedup_existing(v)
}

fn dev_caches() -> Vec<PathBuf> {
    let c = cache_dir();
    let h = home();
    dedup_existing(vec![
        c.join("pip"),
        c.join("uv"),
        c.join("Yarn"),
        c.join("go-build"),
        c.join("JetBrains"),
        h.join(".npm/_cacache"),
        h.join(".cargo/registry/cache"),
        h.join("Library/Developer/Xcode/DerivedData"),
    ])
}

pub fn items() -> Vec<CleanItem> {
    let mut v = vec![
        CleanItem {
            id: "browsers",
            title: "Browser caches",
            hint: "Chrome, Firefox, Edge, Brave, Opera, Vivaldi, Yandex, Zen",
            icon: "web-browser-symbolic",
            root: false,
            size: || Some(paths_size(&browser_caches())),
            run: || {
                remove_all(&browser_caches());
                tr("browser caches removed").into()
            },
        },
        CleanItem {
            id: "cache",
            title: "Apps & messengers",
            hint: "Discord, Telegram, Spotify, Slack, VS Code",
            icon: "folder-download-symbolic",
            root: false,
            size: || Some(paths_size(&app_and_messenger_caches())),
            run: || {
                remove_all(&app_and_messenger_caches());
                tr("application caches removed").into()
            },
        },
        CleanItem {
            id: "trash",
            title: "Trash",
            hint: "Deleted files in your trash",
            icon: "user-trash-symbolic",
            root: false,
            size: || Some(paths_size(&trash_paths())),
            run: || {
                remove_all(&trash_paths());
                tr("trash emptied").into()
            },
        },
    ];
    if !dev_caches().is_empty() {
        v.push(CleanItem {
            id: "dev",
            title: "Developer caches",
            hint: "pip, npm, cargo, Xcode DerivedData, JetBrains",
            icon: "utilities-terminal-symbolic",
            root: false,
            size: || Some(paths_size(&dev_caches())),
            run: || {
                remove_all(&dev_caches());
                tr("developer caches removed").into()
            },
        });
    }
    if which("brew") {
        v.push(CleanItem {
            id: "brew",
            title: "Homebrew downloads",
            hint: "brew cleanup",
            icon: "system-software-install-symbolic",
            root: false,
            size: || None,
            run: || {
                let o = run("brew", &["cleanup", "--prune=all"]);
                o.stdout.lines().last().map(str::to_string).unwrap_or_else(|| tr("done").into())
            },
        });
    }
    v
}
