//! Windows platform helpers (drive letters, UAC via PowerShell).

use std::collections::HashSet;
use std::fs::Metadata;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_SPARSE_FILE, GetCompressedFileSizeW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives,
    GetVolumeInformationW, INVALID_FILE_SIZE,
};
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

use super::{DiskEntry, Elevated};
use crate::util::human;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOTE: u32 = 4;

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

pub fn system_root() -> String {
    match std::env::var("SystemDrive") {
        Ok(d) if !d.is_empty() => {
            if d.ends_with('\\') {
                d
            } else {
                format!("{d}\\")
            }
        }
        _ => "C:\\".to_string(),
    }
}

/// Logical file size, treating cloud-only OneDrive placeholders as 0 local bytes.
pub fn alloc_size(md: &Metadata) -> u64 {
    if md.file_attributes() & FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS != 0 {
        return 0;
    }
    md.file_size()
}

/// On-disk size: uses `GetCompressedFileSizeW` for NTFS-compressed and sparse files.
pub fn file_alloc_size(path: &Path, md: &Metadata) -> u64 {
    let attrs = md.file_attributes();
    if attrs & FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS != 0 {
        return 0;
    }
    if attrs & (FILE_ATTRIBUTE_COMPRESSED | FILE_ATTRIBUTE_SPARSE_FILE) != 0 {
        let wp = wide_path(path);
        let mut high = 0u32;
        // SAFETY: `wp` is NUL-terminated and `high` is a valid out-pointer.
        let low = unsafe { GetCompressedFileSizeW(wp.as_ptr(), &mut high) };
        if low != INVALID_FILE_SIZE || unsafe { GetLastError() } == 0 {
            return ((high as u64) << 32) | (low as u64);
        }
    }
    md.file_size()
}

pub fn hardlink_id(_md: &Metadata) -> Option<(u64, u64)> {
    None
}

pub fn disk_usage(path: &str) -> (u64, u64, u64) {
    let p = wide(path);
    let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
    // SAFETY: `p` is NUL-terminated, the out-pointers are valid for the call.
    let ok = unsafe { GetDiskFreeSpaceExW(p.as_ptr(), &mut avail, &mut total, &mut free) };
    if ok == 0 { (0, 0, 0) } else { (total, total.saturating_sub(free), avail) }
}

pub fn total_available(paths: &[&Path]) -> u64 {
    let mut seen_roots = HashSet::new();
    let mut total = 0u64;
    for p in paths {
        let Some(std::path::Component::Prefix(pref)) = p.components().next() else { continue };
        let root = format!("{}\\", pref.as_os_str().to_string_lossy().to_ascii_uppercase());
        if seen_roots.insert(root.clone()) {
            total += disk_usage(&root).2;
        }
    }
    total
}

pub fn skip_set(_root: &str) -> HashSet<PathBuf> {
    HashSet::new()
}

fn volume_info(root: &str) -> (String, String) {
    let wroot = wide(root);
    let mut label = [0u16; 261];
    let mut fs_name = [0u16; 261];
    // SAFETY: `wroot` is NUL-terminated; output buffers and their lengths match.
    let ok = unsafe {
        GetVolumeInformationW(
            wroot.as_ptr(),
            label.as_mut_ptr(),
            label.len() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            fs_name.as_mut_ptr(),
            fs_name.len() as u32,
        )
    };
    if ok == 0 {
        return (String::new(), String::new());
    }
    let to_str = |buf: &[u16]| {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    };
    (to_str(&label), to_str(&fs_name))
}

pub fn list_disks() -> Vec<DiskEntry> {
    // SAFETY: plain Win32 calls without pointers to our memory (other than NUL-terminated strings).
    let mask = unsafe { GetLogicalDrives() };
    let mut v = Vec::new();
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + i as u8) as char);
        let kind = unsafe { GetDriveTypeW(wide(&root).as_ptr()) };
        let kind_name = match kind {
            DRIVE_FIXED => "Local disk",
            DRIVE_REMOVABLE => "Removable",
            DRIVE_REMOTE => "Network",
            _ => continue,
        };
        let (total, _, _) = disk_usage(&root);
        if total == 0 {
            continue; // empty card reader, disconnected share
        }
        let (label, fs_name) = volume_info(&root);
        let title = if label.is_empty() { root.clone() } else { format!("{label} · {root}") };
        let kind_tr = crate::i18n::lookup(crate::i18n::current(), kind_name);
        let sub =
            if fs_name.is_empty() { format!("{kind_tr}, {}", human(total)) } else { format!("{kind_tr}, {fs_name}, {}", human(total)) };
        v.push(DiskEntry { title, sub, dev: Some(root.clone()), mount: Some(root) });
    }
    v
}

/// Windows drives are always mounted.
pub fn mount_ro(dev: &str) -> Result<String, String> {
    Ok(dev.to_string())
}

pub fn unmount(_dev: &str) {}

pub fn open_path(p: &Path) {
    let _ = Command::new("explorer").arg(p).creation_flags(CREATE_NO_WINDOW).spawn();
}

pub fn os_locale() -> Option<String> {
    let mut buf = [0u16; 85];
    // SAFETY: buffer length is passed along; LOCALE_NAME_MAX_LENGTH is 85.
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
}

pub fn attach_console() {
    // SAFETY: no pointers involved.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// PowerShell single-quote escaping.
fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Re-launch `exe` through UAC. An elevated process cannot share pipes with us, so the helper is
/// told (`--out FILE`) to write its report to a temporary file which we read afterwards.
pub fn run_elevated(exe: &Path, args: &[String]) -> Elevated {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("diskwiz-{}-{stamp:x}-{seq}.out", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let mut full: Vec<String> = vec!["--out".into(), out.to_string_lossy().into_owned()];
    full.extend(args.iter().cloned());
    let arglist = full.iter().map(|a| ps_quote(&crate::util::quote_win_arg(a))).collect::<Vec<_>>().join(",");
    let script = format!(
        "Start-Process -FilePath {} -ArgumentList {} -Verb RunAs -Wait -WindowStyle Hidden",
        ps_quote(&exe.to_string_lossy()),
        arglist
    );
    let res =
        Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]).creation_flags(CREATE_NO_WINDOW).output();
    let report = std::fs::read_to_string(&out);
    let _ = std::fs::remove_file(&out);
    match (res, report) {
        (Ok(_), Ok(text)) => Elevated::Done { stdout: text, stderr: String::new(), ok: true },
        // PowerShell failed and the helper never ran: the UAC prompt was declined.
        (Ok(_), Err(_)) => Elevated::Cancelled,
        (Err(e), _) => Elevated::Failed(format!("powershell: {e}")),
    }
}
