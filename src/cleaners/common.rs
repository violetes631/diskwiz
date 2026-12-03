//! Helpers used by several platforms.

use std::path::{Path, PathBuf};

use crate::util::{cache_dir, config_dir, home, list_dir};

/// Subdirectories inside Chromium / Electron apps that only hold regenerable caches.
const ELECTRON_CACHES: &[&str] =
    &["Cache", "Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "GrShaderCache", "ShaderCache"];

/// Keep only existing paths, sorted and deduplicated.
pub fn dedup_existing(mut v: Vec<PathBuf>) -> Vec<PathBuf> {
    v.retain(|p| p.exists());
    v.sort();
    v.dedup();
    v
}

/// Regenerable cache folders inside an Electron app directory (Discord, Slack, VS Code, etc.).
/// Never touches the root config directory, cookies, tokens, or user settings.
pub fn electron_caches(base: &Path, extra: &[&str]) -> Vec<PathBuf> {
    if !base.is_dir() {
        return Vec::new();
    }
    ELECTRON_CACHES.iter().chain(extra).map(|sub| base.join(sub)).filter(|p| p.exists()).collect()
}

/// Regenerable cache folders across Chromium-family profiles (`Default`, `Profile *`).
#[allow(dead_code)]
pub fn chromium_profile_caches(user_data: &Path) -> Vec<PathBuf> {
    if !user_data.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for sub in ["ShaderCache", "GrShaderCache", "GraphiteDawnCache", "Crashpad/reports"] {
        let p = user_data.join(sub);
        if p.exists() {
            out.push(p);
        }
    }
    for profile in list_dir(user_data) {
        let name = profile.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name == "Default" || name.starts_with("Profile ") || name == "Guest Profile" {
            out.extend(electron_caches(&profile, &["Service Worker/CacheStorage", "Service Worker/ScriptCache"]));
        }
    }
    out
}

/// Regenerable cache folders across Firefox-family profiles (`cache2`, `startupCache`, `thumbnails`).
#[allow(dead_code)]
pub fn firefox_profile_caches(profiles_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for profile in list_dir(profiles_dir) {
        for sub in ["cache2", "startupCache", "thumbnails"] {
            let p = profile.join(sub);
            if p.exists() {
                out.push(p);
            }
        }
    }
    out
}

/// Regenerable media/file caches inside Telegram Desktop (`tdata/user_data/{cache,media_cache}`).
/// Auth keys and chat settings live directly in `tdata` and are never touched.
pub fn telegram_caches(base: &Path) -> Vec<PathBuf> {
    let ud = base.join("tdata").join("user_data");
    ["cache", "media_cache"].iter().map(|sub| ud.join(sub)).filter(|p| p.exists()).collect()
}

/// Parse the user's `caches.txt`: one path per line, `#` starts a comment.
/// Relative paths are relative to the cache directory, `~/` is the home directory.
/// Anything that would remove a filesystem root or the home directory itself is dropped.
pub fn parse_extra_caches(text: &str, cache: &Path, home: &Path) -> Vec<PathBuf> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .map(|l| match l.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => cache.join(l), // join() keeps absolute paths as they are
        })
        .filter(|p| !p.components().any(|c| matches!(c, std::path::Component::ParentDir)))
        .filter(|p| p != home && p != cache && !home.starts_with(p) && crate::util::depth(p) >= 2)
        .collect()
}

/// Path to the user's extra cache list (`~/.config/diskwiz/caches.txt`).
pub fn extra_caches_file() -> PathBuf {
    config_dir().join("diskwiz").join("caches.txt")
}

/// Known cache folders (relative to the cache dir) plus the user's own, only those that exist.
pub fn existing_caches(known: &[&str]) -> Vec<PathBuf> {
    let cache = cache_dir();
    let mut v: Vec<PathBuf> = known.iter().map(|n| cache.join(n)).collect();
    if let Ok(text) = std::fs::read_to_string(extra_caches_file()) {
        v.extend(parse_extra_caches(&text, &cache, &home()));
    }
    dedup_existing(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_relative_absolute_and_home_paths() {
        let cache = Path::new("/home/u/.cache");
        let home = Path::new("/home/u");
        let text = "# comment\nspotify\n\n  beamng-earth  # inline\n~/Games/cache\n/var/tmp/foo\n";
        let v = parse_extra_caches(text, cache, home);
        assert_eq!(
            v,
            [
                PathBuf::from("/home/u/.cache/spotify"),
                PathBuf::from("/home/u/.cache/beamng-earth"),
                PathBuf::from("/home/u/Games/cache"),
                PathBuf::from("/var/tmp/foo"),
            ]
        );
    }

    #[test]
    fn rejects_dangerous_entries() {
        let cache = Path::new("/home/u/.cache");
        let home = Path::new("/home/u");
        let v = parse_extra_caches("/\n/usr\n/home\n/home/u\n~/\n../../etc\n.\n", cache, home);
        assert!(v.is_empty(), "{v:?}");
    }

    #[test]
    fn electron_and_telegram_helpers_only_pick_cache_dirs() {
        let d = tempfile::tempdir().unwrap();
        let discord = d.path().join("discord");
        std::fs::create_dir_all(discord.join("Cache")).unwrap();
        std::fs::create_dir_all(discord.join("Code Cache")).unwrap();
        std::fs::create_dir_all(discord.join("Local Storage")).unwrap();
        std::fs::write(discord.join("settings.json"), b"{}").unwrap();

        let dc = electron_caches(&discord, &["Crashpad/reports"]);
        assert_eq!(dc.len(), 2);
        assert!(dc.iter().all(|p| p.ends_with("Cache") || p.ends_with("Code Cache")));

        let tg = d.path().join("Telegram Desktop");
        std::fs::create_dir_all(tg.join("tdata/user_data/media_cache")).unwrap();
        std::fs::write(tg.join("tdata/key_datas"), b"secret").unwrap();
        let tc = telegram_caches(&tg);
        assert_eq!(tc, [tg.join("tdata/user_data/media_cache")]);
    }

    #[test]
    fn chromium_helper_scans_multiple_profiles_without_touching_cookies() {
        let d = tempfile::tempdir().unwrap();
        let ud = d.path().join("User Data");
        std::fs::create_dir_all(ud.join("Default/Cache")).unwrap();
        std::fs::create_dir_all(ud.join("Default/GPUCache")).unwrap();
        std::fs::write(ud.join("Default/Cookies"), b"auth").unwrap();
        std::fs::create_dir_all(ud.join("Profile 1/Code Cache")).unwrap();
        std::fs::create_dir_all(ud.join("System Profile/Cache")).unwrap();

        let found = dedup_existing(chromium_profile_caches(&ud));
        assert_eq!(found, [ud.join("Default/Cache"), ud.join("Default/GPUCache"), ud.join("Profile 1/Code Cache")]);
    }
}
