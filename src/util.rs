//! Shared utility helpers.

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::i18n::{Lang, lookup};
use crate::platform;

/// 1536 -> "1.5 KiB".
pub fn human(n: u64) -> String {
    human_in(n, crate::i18n::current())
}

pub fn human_in(n: u64, lang: Lang) -> String {
    let units = ["B", "KiB", "MiB", "GiB", "TiB"].map(|u| lookup(lang, u));
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{} {}", n, units[0]) } else { format!("{:.1} {}", v, units[i]) }
}

/// 1234567 -> "1 234 567".
pub fn spaced(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" }))
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// Per-user cache directory (`$XDG_CACHE_HOME`, `%LOCALAPPDATA%`, `~/Library/Caches`).
pub fn cache_dir() -> PathBuf {
    if cfg!(windows) {
        env_dir("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData\\Local"))
    } else if cfg!(target_os = "macos") {
        home().join("Library/Caches")
    } else {
        env_dir("XDG_CACHE_HOME").unwrap_or_else(|| home().join(".cache"))
    }
}

/// Per-user data directory (`$XDG_DATA_HOME`, `%LOCALAPPDATA%`, `~/Library/Application Support`).
pub fn data_dir() -> PathBuf {
    if cfg!(windows) {
        env_dir("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData\\Local"))
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support")
    } else {
        env_dir("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"))
    }
}

/// Per-user configuration directory.
pub fn config_dir() -> PathBuf {
    if cfg!(windows) {
        env_dir("APPDATA").unwrap_or_else(|| home().join("AppData\\Roaming"))
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support")
    } else {
        env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
    }
}

/// Quote one command-line argument the way Windows programs (MSVCRT / `CommandLineToArgvW`)
/// split it again: `C:\Users\John Smith\x` -> `"C:\Users\John Smith\x"`.
/// Needed because `Start-Process -ArgumentList` joins its items with plain spaces.
pub fn quote_win_arg(a: &str) -> String {
    if !a.is_empty() && !a.contains([' ', '\t', '"']) {
        return a.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0;
    for c in a.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(backslashes));
                backslashes = 0;
                out.push(c);
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
    out
}

pub struct Output {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Run a command and capture its output with `LC_ALL=C` so parsed output has a stable format.
pub fn run(cmd: &str, args: &[&str]) -> Output {
    let mut command = Command::new(cmd);
    command.args(args).env("LC_ALL", "C").env("LANG", "C");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    match command.output() {
        Ok(o) => Output {
            ok: o.status.success(),
            stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        },
        Err(e) => Output { ok: false, stdout: String::new(), stderr: e.to_string() },
    }
}

/// Is `cmd` an executable on `PATH` (plus the sbin dirs a non-root PATH often lacks)?
pub fn which(cmd: &str) -> bool {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if cfg!(unix) {
        dirs.extend(["/usr/sbin", "/sbin", "/usr/local/sbin"].map(PathBuf::from));
    }
    let names: Vec<String> =
        if cfg!(windows) { vec![format!("{cmd}.exe"), format!("{cmd}.cmd"), cmd.to_string()] } else { vec![cmd.to_string()] };
    dirs.iter().any(|d| names.iter().any(|n| is_executable(&d.join(n))))
}

fn is_executable(p: &Path) -> bool {
    let Ok(md) = fs::metadata(p) else { return false };
    if !md.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        md.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Allocated size of a path (recursively, iteratively), like `du`. Symlinks are not followed.
pub fn path_size(p: &Path) -> u64 {
    let Ok(md) = fs::symlink_metadata(p) else { return 0 };
    let mut total = platform::file_alloc_size(p, &md);
    if !md.is_dir() {
        return total;
    }
    let mut stack = vec![p.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => {
                    total += platform::alloc_size(&m);
                    stack.push(e.path());
                }
                Ok(m) => total += platform::file_alloc_size(&e.path(), &m),
                Err(_) => {}
            }
        }
    }
    total
}

/// Allocated size of the entries inside `dir`.
/// Returns `None` when `dir` exists but cannot be read due to permissions (so the caller does not
/// mistake an unreadable administrator folder for an empty one), and `Some(0)` if it is missing.
pub fn dir_contents_size(dir: &Path) -> Option<u64> {
    match fs::read_dir(dir) {
        Ok(rd) => {
            let mut total = 0u64;
            for e in rd.flatten() {
                total += path_size(&e.path());
            }
            Some(total)
        }
        Err(e) if e.kind() == ErrorKind::PermissionDenied => None,
        Err(_) => Some(0),
    }
}

/// Sum of [`dir_contents_size`] across several directories; returns `None` only when nothing could
/// be measured because at least one directory was unreadable.
pub fn dirs_contents_size(dirs: &[&Path]) -> Option<u64> {
    let mut total = 0u64;
    let mut any_denied = false;
    for d in dirs {
        match dir_contents_size(d) {
            Some(n) => total += n,
            None => any_denied = true,
        }
    }
    if total == 0 && any_denied { None } else { Some(total) }
}

pub fn paths_size(v: &[PathBuf]) -> u64 {
    v.iter().map(|p| path_size(p)).sum()
}

/// Remove a file or a whole directory tree on a best-effort basis: if one entry fails
/// (busy file, permissions), sibling entries are still removed. Symlinks are never followed.
pub fn remove_path(p: &Path) {
    let Ok(md) = fs::symlink_metadata(p) else { return };
    if !md.is_dir() {
        let _ = fs::remove_file(p);
        return;
    }
    let mut stack = vec![(p.to_path_buf(), false)];
    while let Some((cur, expanded)) = stack.pop() {
        if expanded {
            let _ = fs::remove_dir(&cur);
            continue;
        }
        stack.push((cur.clone(), true));
        if let Ok(rd) = fs::read_dir(&cur) {
            for e in rd.flatten() {
                let child = e.path();
                match fs::symlink_metadata(&child) {
                    Ok(m) if m.is_dir() => stack.push((child, false)),
                    Ok(_) => {
                        let _ = fs::remove_file(&child);
                    }
                    Err(_) => {}
                }
            }
        }
    }
}

/// Immediate children of `dir` (empty if it cannot be read).
pub fn list_dir(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}

/// Number of real path segments, ignoring the root and a Windows drive prefix:
/// `/usr` and `C:\Windows` are 1, `/var/tmp` and `C:\Users\me` are 2.
pub fn depth(p: &Path) -> usize {
    p.components().filter(|c| matches!(c, Component::Normal(_))).count()
}

/// Is deleting `p` obviously a terrible idea (filesystem root, a top-level system folder such as
/// `/usr` or `C:\Windows`, the home directory, or a folder that contains it)?
pub fn is_dangerous_target(p: &Path) -> bool {
    is_dangerous_in(p, &home())
}

fn is_dangerous_in(p: &Path, home: &Path) -> bool {
    p.parent().is_none() || depth(p) < 2 || p == home || home.starts_with(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_formats() {
        let h = |n| human_in(n, Lang::En);
        assert_eq!(h(0), "0 B");
        assert_eq!(h(1023), "1023 B");
        assert_eq!(h(1024), "1.0 KiB");
        assert_eq!(h(1536), "1.5 KiB");
        assert_eq!(h(5 * 1024 * 1024 * 1024), "5.0 GiB");
        assert_eq!(human_in(1024, Lang::Ru), "1.0 КиБ");
    }

    #[test]
    fn spaced_groups_thousands() {
        assert_eq!(spaced(0), "0");
        assert_eq!(spaced(999), "999");
        assert_eq!(spaced(1000), "1 000");
        assert_eq!(spaced(1234567), "1 234 567");
    }

    #[test]
    fn dangerous_targets() {
        assert!(is_dangerous_target(Path::new("/")));
        assert!(is_dangerous_target(Path::new("/usr")));
        assert!(!is_dangerous_target(Path::new("/var/cache/foo")));
    }

    #[test]
    fn quotes_windows_arguments() {
        assert_eq!(quote_win_arg("--out"), "--out");
        assert_eq!(quote_win_arg(""), "\"\"");
        assert_eq!(quote_win_arg(r"C:\Users\John Smith\t.out"), r#""C:\Users\John Smith\t.out""#);
        assert_eq!(quote_win_arg(r"C:\dir with space\"), r#""C:\dir with space\\""#);
        assert_eq!(quote_win_arg(r#"say "hi""#), r#""say \"hi\"""#);
    }

    #[test]
    fn shallow_and_home_related_paths_are_dangerous() {
        let home = Path::new("/home/u/work");
        assert!(is_dangerous_in(Path::new("/home"), home)); // too shallow
        assert!(is_dangerous_in(Path::new("/home/u"), home)); // contains the home dir
        assert!(is_dangerous_in(home, home));
        assert!(!is_dangerous_in(Path::new("/home/u/work/cache"), home));
        assert!(!is_dangerous_in(Path::new("/var/tmp/foo"), home));
        assert_eq!(depth(Path::new("/")), 0);
        assert_eq!(depth(Path::new("/usr")), 1);
        assert_eq!(depth(Path::new("/var/tmp")), 2);
    }

    #[cfg(windows)]
    #[test]
    fn windows_system_folders_are_dangerous() {
        let home = Path::new(r"C:\Users\me");
        for p in [r"C:\", r"C:\Windows", r"C:\Users", r"C:\Program Files", r"D:\Data", r"C:\Users\me"] {
            assert!(is_dangerous_in(Path::new(p), home), "{p}");
        }
        assert!(!is_dangerous_in(Path::new(r"C:\Users\me\AppData\Local\Temp\x"), home));
        assert!(!is_dangerous_in(Path::new(r"D:\Games\cache"), home));
    }

    #[test]
    fn path_size_counts_nested_files() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("a")).unwrap();
        std::fs::write(d.path().join("a/f"), vec![1u8; 100_000]).unwrap();
        assert!(path_size(d.path()) >= 100_000);
        remove_path(&d.path().join("a"));
        assert!(!d.path().join("a").exists());
    }

    #[cfg(unix)]
    #[test]
    fn remove_path_is_best_effort_and_ignores_symlink_targets() {
        use std::os::unix::fs::PermissionsExt;

        let d = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let outside_file = outside.path().join("keep.txt");
        fs::write(&outside_file, b"important").unwrap();

        let target = d.path().join("cache");
        let locked = target.join("locked");
        let sibling = target.join("removable");
        fs::create_dir_all(&locked).unwrap();
        fs::create_dir_all(&sibling).unwrap();
        fs::write(locked.join("stuck"), b"1").unwrap();
        fs::write(sibling.join("ok"), b"2").unwrap();
        std::os::unix::fs::symlink(outside.path(), target.join("link")).unwrap();

        // Only test locked-dir behavior when not running as root.
        let non_root = unsafe { libc::geteuid() } != 0;
        if non_root {
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        }
        remove_path(&target);
        if non_root {
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        }

        // Sibling and symlink must be removed even if `locked` failed; symlink target untouched.
        assert!(!sibling.exists());
        assert!(!target.join("link").exists());
        assert!(outside_file.exists());
    }

    #[cfg(unix)]
    #[test]
    fn dir_contents_size_distinguishes_denied_from_empty() {
        use std::os::unix::fs::PermissionsExt;

        let d = tempfile::tempdir().unwrap();
        assert_eq!(dir_contents_size(&d.path().join("missing")), Some(0));
        assert_eq!(dir_contents_size(d.path()), Some(0));

        if unsafe { libc::geteuid() } != 0 {
            let secret = d.path().join("secret");
            fs::create_dir(&secret).unwrap();
            fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
            let res = dir_contents_size(&secret);
            fs::set_permissions(&secret, fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(res, None);
        }
    }

    #[cfg(unix)]
    #[test]
    fn executable_check_requires_execute_bit() {
        use std::os::unix::fs::PermissionsExt;

        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("tool");
        fs::write(&f, b"#!/bin/sh\n").unwrap();
        fs::set_permissions(&f, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!is_executable(&f));
        fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(is_executable(&f));
    }
}
