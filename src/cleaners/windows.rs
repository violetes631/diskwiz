//! Windows cleanup items.

use std::path::PathBuf;

use super::common::{chromium_profile_caches, dedup_existing, electron_caches, existing_caches, firefox_profile_caches, telegram_caches};
use super::{CleanItem, remove_all};
use crate::i18n::tr;
use crate::platform;
use crate::util::{cache_dir, config_dir, dir_contents_size, dirs_contents_size, home, list_dir, path_size, paths_size, run};

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

fn windir() -> PathBuf {
    env_path("SystemRoot").unwrap_or_else(|| PathBuf::from("C:\\Windows"))
}

fn program_data() -> PathBuf {
    env_path("ProgramData").unwrap_or_else(|| PathBuf::from("C:\\ProgramData"))
}

fn user_temp() -> Vec<PathBuf> {
    list_dir(&std::env::temp_dir())
}

/// Cache folders of Chromium-, Opera- and Firefox-based browsers.
fn browser_caches() -> Vec<PathBuf> {
    let local = cache_dir();
    let mut v = Vec::new();
    for base in
        ["Google\\Chrome", "Microsoft\\Edge", "BraveSoftware\\Brave-Browser", "Chromium", "Vivaldi", "Yandex\\YandexBrowser", "Thorium"]
    {
        v.extend(chromium_profile_caches(&local.join(base).join("User Data")));
    }
    for opera in ["Opera Software\\Opera Stable", "Opera Software\\Opera GX Stable"] {
        v.extend(electron_caches(&local.join(opera), &[]));
    }
    for gecko in ["Mozilla\\Firefox\\Profiles", "Waterfox\\Profiles", "LibreWolf\\Profiles", "zen\\Profiles"] {
        v.extend(firefox_profile_caches(&local.join(gecko)));
    }
    dedup_existing(v)
}

/// Regenerable caches of popular desktop apps and messengers (never logins/settings).
fn app_and_messenger_caches() -> Vec<PathBuf> {
    let local = cache_dir();
    let roaming = config_dir();
    let mut v = existing_caches(&[]);

    // Discord variants and other Electron messengers/apps in %APPDATA%.
    for app in [
        "discord",
        "discordcanary",
        "discordptb",
        "vesktop",
        "Vencord",
        "ArmCord",
        "dorion",
        "Slack",
        "Element",
        "Microsoft\\Teams",
        "Microsoft\\Skype for Desktop",
        "obsidian",
        "Notion",
    ] {
        v.extend(electron_caches(&roaming.join(app), &["Crashpad\\reports"]));
    }
    for editor in ["Code", "VSCodium"] {
        v.extend(electron_caches(&roaming.join(editor), &["CachedData", "CachedExtensionVSIXs", "Crashpad\\reports"]));
    }

    // New Microsoft Teams WebView cache.
    v.extend(electron_caches(&local.join("Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams\\EBWebView\\Default"), &[]));

    // Telegram Desktop media/file caches.
    v.extend(telegram_caches(&roaming.join("Telegram Desktop")));

    // Spotify audio/image cache (settings and login live in %APPDATA%\Spotify).
    v.push(local.join("Spotify\\Storage"));
    v.push(local.join("Spotify\\Data"));

    // Zoom caches/logs and user crash dumps.
    v.push(roaming.join("Zoom\\logs"));
    v.push(roaming.join("Zoom\\WebviewCache"));
    v.extend(list_dir(&local.join("CrashDumps")));

    dedup_existing(v)
}

/// Game launchers and GPU / DirectX shader caches.
fn gaming_caches() -> Vec<PathBuf> {
    let local = cache_dir();
    let roaming = config_dir();
    let pdata = program_data();
    let mut v = Vec::new();

    // GPU & DirectX shader caches.
    for sub in [
        "D3DSCache",
        "NVIDIA\\DXCache",
        "NVIDIA\\GLCache",
        "NVIDIA Corporation\\NV_Cache",
        "AMD\\DxCache",
        "AMD\\GLCache",
        "AMD\\DxcCache",
        "AMD\\VkCache",
        "Intel\\ShaderCache",
    ] {
        v.push(local.join(sub));
    }
    v.push(roaming.join("NVIDIA\\ComputeCache"));

    // Steam web cache, logs and dumps.
    v.push(local.join("Steam\\htmlcache"));
    let pf86 = env_path("ProgramFiles(x86)").unwrap_or_else(|| PathBuf::from("C:\\Program Files (x86)"));
    for sub in ["appcache\\httpcache", "logs", "dumps"] {
        v.push(pf86.join("Steam").join(sub));
    }

    // Epic Games Launcher webcache*, logs and crash reports.
    let epic_saved = local.join("EpicGamesLauncher\\Saved");
    for entry in list_dir(&epic_saved) {
        if entry.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("webcache")) {
            v.push(entry);
        }
    }
    v.push(epic_saved.join("Logs"));
    v.push(epic_saved.join("Crashes"));

    // Battle.net, Riot Client, EA App / Origin, Ubisoft Connect, Roblox.
    v.push(local.join("Battle.net\\Cache"));
    v.push(pdata.join("Blizzard Entertainment\\Battle.net\\Cache"));
    v.push(local.join("Riot Games\\Riot Client\\Logs"));
    v.push(local.join("Riot Games\\Riot Client\\Data\\Cache"));
    v.push(local.join("Electronic Arts\\EA Desktop\\cache"));
    v.push(local.join("Origin\\Web Cache"));
    v.push(local.join("Ubisoft Game Launcher\\cache"));
    v.push(local.join("Ubisoft Game Launcher\\logs"));
    v.push(local.join("Roblox\\logs"));
    v.push(local.join("Roblox\\Downloads"));

    dedup_existing(v)
}

/// Package manager and build tool caches.
fn dev_caches() -> Vec<PathBuf> {
    let local = cache_dir();
    let roaming = config_dir();
    let h = home();
    let mut v = vec![
        local.join("pip\\Cache"),
        local.join("uv\\cache"),
        local.join("npm-cache"),
        roaming.join("npm-cache"),
        local.join("Yarn\\Cache"),
        local.join("pnpm-cache"),
        local.join("go-build"),
        local.join("NuGet\\v3-cache"),
        h.join(".cargo\\registry\\cache"),
    ];
    for ide in list_dir(&local.join("JetBrains")) {
        v.push(ide.join("caches"));
        v.push(ide.join("log"));
    }
    dedup_existing(v)
}

fn thumbnail_cache() -> Vec<PathBuf> {
    let dir = cache_dir().join("Microsoft\\Windows\\Explorer");
    list_dir(&dir)
        .into_iter()
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("thumbcache_")))
        .collect()
}

/// `X:\$Recycle.Bin\<SID>` of mounted local/removable drives (avoids probing dead network letters).
fn recycle_bins() -> Vec<PathBuf> {
    platform::list_disks()
        .into_iter()
        .filter_map(|d| d.mount)
        .map(|m| PathBuf::from(m).join("$Recycle.Bin"))
        .filter(|p| p.is_dir())
        .flat_map(|p| list_dir(&p))
        .filter(|p| p.is_dir())
        .collect()
}

fn update_cache_dir() -> PathBuf {
    windir().join("SoftwareDistribution\\Download")
}

fn delivery_opt_dir() -> PathBuf {
    windir().join("ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization\\Cache")
}

fn system_temp_dir() -> PathBuf {
    windir().join("Temp")
}

fn error_reports_dir() -> PathBuf {
    program_data().join("Microsoft\\Windows\\WER")
}

fn windows_log_dirs() -> [PathBuf; 3] {
    let w = windir();
    [w.join("Logs\\CBS"), w.join("Minidump"), w.join("LiveKernelReports")]
}

fn windows_memory_dump() -> PathBuf {
    windir().join("MEMORY.DMP")
}

fn windows_logs_size() -> Option<u64> {
    let dirs = windows_log_dirs();
    let refs: Vec<&std::path::Path> = dirs.iter().map(PathBuf::as_path).collect();
    let dump = path_size(&windows_memory_dump());
    match dirs_contents_size(&refs) {
        Some(n) => Some(n + dump),
        None if dump > 0 => Some(dump),
        None => None,
    }
}

fn powershell(cmd: &str) -> bool {
    run("powershell", &["-NoProfile", "-NonInteractive", "-Command", cmd]).ok
}

pub fn items() -> Vec<CleanItem> {
    let mut v = vec![
        CleanItem {
            id: "temp",
            title: "Temporary files",
            hint: "%TEMP% — files in use are skipped",
            icon: "folder-download-symbolic",
            root: false,
            size: || Some(paths_size(&user_temp())),
            run: || {
                remove_all(&user_temp());
                tr("temporary files removed").into()
            },
        },
        CleanItem {
            id: "browsers",
            title: "Browser caches",
            hint: "Chrome, Edge, Brave, Opera, Vivaldi, Yandex, Firefox, Zen",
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
            hint: "Discord, Telegram, Spotify, Teams, Slack, VS Code, crash dumps",
            icon: "folder-download-symbolic",
            root: false,
            size: || Some(paths_size(&app_and_messenger_caches())),
            run: || {
                remove_all(&app_and_messenger_caches());
                tr("application caches removed").into()
            },
        },
        CleanItem {
            id: "thumbnails",
            title: "Thumbnail cache",
            hint: "Explorer thumbnails — rebuilt on demand",
            icon: "image-x-generic-symbolic",
            root: false,
            size: || Some(paths_size(&thumbnail_cache())),
            run: || {
                remove_all(&thumbnail_cache());
                tr("thumbnail cache removed").into()
            },
        },
        CleanItem {
            id: "trash",
            title: "Recycle Bin",
            hint: "Deleted files in the Recycle Bin",
            icon: "user-trash-symbolic",
            root: false,
            size: || Some(paths_size(&recycle_bins())),
            run: || {
                if powershell("Clear-RecycleBin -Force -ErrorAction SilentlyContinue") {
                    tr("trash emptied").into()
                } else {
                    tr("done").into()
                }
            },
        },
    ];
    if !gaming_caches().is_empty() {
        v.push(CleanItem {
            id: "gaming",
            title: "Gaming & GPU caches",
            hint: "Steam, Epic, Battle.net, Riot, DirectX, NVIDIA & AMD shaders",
            icon: "input-gaming-symbolic",
            root: false,
            size: || Some(paths_size(&gaming_caches())),
            run: || {
                remove_all(&gaming_caches());
                tr("gaming and GPU caches removed").into()
            },
        });
    }
    if !dev_caches().is_empty() {
        v.push(CleanItem {
            id: "dev",
            title: "Developer caches",
            hint: "pip, npm, cargo, go-build, yarn, NuGet, JetBrains",
            icon: "utilities-terminal-symbolic",
            root: false,
            size: || Some(paths_size(&dev_caches())),
            run: || {
                remove_all(&dev_caches());
                tr("developer caches removed").into()
            },
        });
    }
    v.extend([
        CleanItem {
            id: "winupdate",
            title: "Windows Update downloads",
            hint: "SoftwareDistribution\\Download",
            icon: "system-software-install-symbolic",
            root: true,
            size: || dir_contents_size(&update_cache_dir()),
            run: || {
                run("net", &["stop", "wuauserv"]);
                run("net", &["stop", "bits"]);
                remove_all(&list_dir(&update_cache_dir()));
                run("net", &["start", "bits"]);
                run("net", &["start", "wuauserv"]);
                tr("Windows Update cache removed").into()
            },
        },
        CleanItem {
            id: "deliveryopt",
            title: "Delivery Optimization cache",
            hint: "Windows Update peer-to-peer cache",
            icon: "folder-download-symbolic",
            root: true,
            size: || dir_contents_size(&delivery_opt_dir()),
            run: || {
                remove_all(&list_dir(&delivery_opt_dir()));
                tr("Delivery Optimization cache removed").into()
            },
        },
        CleanItem {
            id: "systemtemp",
            title: "System temporary files",
            hint: "C:\\Windows\\Temp",
            icon: "folder-symbolic",
            root: true,
            size: || dir_contents_size(&system_temp_dir()),
            run: || {
                remove_all(&list_dir(&system_temp_dir()));
                tr("temporary files removed").into()
            },
        },
        CleanItem {
            id: "wer",
            title: "Error reports",
            hint: "Windows Error Reporting archives",
            icon: "dialog-warning-symbolic",
            root: true,
            size: || dir_contents_size(&error_reports_dir()),
            run: || {
                remove_all(&list_dir(&error_reports_dir()));
                tr("error reports removed").into()
            },
        },
        CleanItem {
            id: "winlogs",
            title: "System logs & crash dumps",
            hint: "CBS logs, Minidump, MEMORY.DMP",
            icon: "text-x-generic-symbolic",
            root: true,
            size: windows_logs_size,
            run: || {
                for dir in windows_log_dirs() {
                    remove_all(&list_dir(&dir));
                }
                remove_all(&[windows_memory_dump()]);
                tr("system logs and dumps removed").into()
            },
        },
        CleanItem {
            id: "winsxs",
            title: "Component store cleanup",
            hint: "DISM /StartComponentCleanup (can take a few minutes)",
            icon: "computer-symbolic",
            root: true,
            size: || None,
            run: || {
                if run("Dism.exe", &["/Online", "/Cleanup-Image", "/StartComponentCleanup"]).ok {
                    tr("component store cleaned").into()
                } else {
                    tr("DISM failed").into()
                }
            },
        },
    ]);
    v
}
