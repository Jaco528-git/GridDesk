//! Only Windows known folders are scan roots. Read top-level metadata only.
//! Media roots can additionally check whether the immediate child folder is empty.
use crate::{Catalog, DEFAULT_SOURCES, Entry, LIMIT, Source, ext, safe_name};
use std::{
    collections::BTreeSet,
    fs,
    os::windows::{ffi::OsStringExt, fs::MetadataExt},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use windows::{
    Win32::{
        Storage::FileSystem::{
            FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT,
            FILE_ATTRIBUTE_SYSTEM, GetDriveTypeW,
        },
        System::Com::CoTaskMemFree,
        UI::Shell::*,
    },
    core::PCWSTR,
};
pub fn known(src: Source) -> Result<PathBuf, String> {
    let id = match src {
        Source::Desktop => FOLDERID_Desktop,
        Source::Downloads => FOLDERID_Downloads,
        Source::Pictures => FOLDERID_Pictures,
        Source::Music => FOLDERID_Music,
        Source::Videos => FOLDERID_Videos,
        Source::Screenshots => FOLDERID_Screenshots,
    };
    let path = unsafe {
        let pw = SHGetKnownFolderPath(&id, KF_FLAG_DONT_VERIFY, None)
            .map_err(|_| format!("无法定位{}", src.label()))?;
        let s = std::ffi::OsString::from_wide(pw.as_wide());
        CoTaskMemFree(Some(pw.as_ptr().cast()));
        PathBuf::from(s)
    };
    let drive = match path.components().next() {
        Some(std::path::Component::Prefix(prefix)) if path.is_absolute() => match prefix.kind() {
            std::path::Prefix::Disk(d) => d,
            _ => return Err("只盘点本地磁盘上的已知文件夹".into()),
        },
        _ => return Err("无法识别本地磁盘".into()),
    };
    let root = [u16::from(drive), 58, 92, 0];
    if !matches!(unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) }, 2 | 3 | 6) {
        return Err("跳过非本地磁盘".into());
    }
    let meta =
        fs::symlink_metadata(&path).map_err(|_| format!("{}不可访问或尚未创建", src.label()))?;
    if !meta.is_dir() || offline(meta.file_attributes()) {
        return Err(format!("{}为链接或离线目录，已跳过", src.label()));
    }
    Ok(path)
}
fn hidden(flags: u32) -> bool {
    flags & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0
}
fn offline(flags: u32) -> bool {
    flags & (FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_OFFLINE.0) != 0
}
fn temporary(name: &str, dir: bool) -> bool {
    !dir && (name.starts_with("~$")
        || name.eq_ignore_ascii_case("desktop.ini")
        || matches!(
            ext(name).as_str(),
            "part"
                | "crdownload"
                | "tmp"
                | "download"
                | "partial"
                | "opdownload"
                | "filepart"
                | "aria2"
        ))
}
fn empty_view(path: &Path) -> std::io::Result<bool> {
    for result in fs::read_dir(path)? {
        let item = result?;
        if !hidden(item.metadata()?.file_attributes()) {
            return Ok(false);
        }
    }
    Ok(true)
}
fn add(c: &mut Catalog, src: Source, root: &Path) -> Result<(), String> {
    let top = fs::read_dir(root).map_err(|_| format!("无法读取{}", src.label()))?;
    for entry in top {
        let Ok(entry) = entry else {
            c.skipped.unreadable += 1;
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            c.skipped.unreadable += 1;
            continue;
        };
        let flags = meta.file_attributes();
        if offline(flags) {
            c.skipped.links_or_offline += 1;
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else {
            c.skipped.unreadable += 1;
            continue;
        };
        let dir = meta.is_dir();
        if hidden(flags) || temporary(&name, dir) {
            c.skipped.hidden_or_temporary += 1;
            continue;
        }
        if !safe_name(&name, 255) {
            c.skipped.unreadable += 1;
            continue;
        }
        if dir && !DEFAULT_SOURCES.contains(&src) {
            match empty_view(&entry.path()) {
                Ok(true) => {
                    c.skipped.empty_media_folders += 1;
                    continue;
                }
                Ok(false) => {}
                // A permission error must not be treated as evidence of an empty folder.
                Err(_) => {
                    c.skipped.unreadable += 1;
                    continue;
                }
            }
        }
        if c.items.len() >= LIMIT {
            return Err("条目多于 50000，请缩小盘点来源".into());
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        c.items
            .push(Entry::new(src, name, dir, Some(meta.len()), modified));
    }
    Ok(())
}
pub fn roots(sources: &[Source]) -> Result<Catalog, String> {
    let mut c = Catalog::new(sources.to_owned(), false);
    let mut paths = BTreeSet::new();
    for &src in sources {
        let path = known(src)?;
        if !paths.insert(path.to_string_lossy().to_lowercase()) {
            return Err("两个来源指向同一目录，请分别查看".into());
        }
        add(&mut c, src, &path)?;
    }
    c.items.sort_by(|a, b| {
        b.modified_unix
            .cmp(&a.modified_unix)
            .then(a.source.cmp(&b.source))
            .then(a.name.cmp(&b.name))
    });
    c.validate()?;
    Ok(c)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unfinished_files() {
        for n in [
            "x.crdownload",
            "y.PART",
            "~$a.docx",
            "desktop.ini",
            "8.aria2",
        ] {
            assert!(temporary(n, false));
            assert!(!temporary(n, true))
        }
        assert!(!temporary("a.part.pdf", false))
    }
    #[test]
    fn scan_flags() {
        assert!(hidden(2) && hidden(4));
        assert!(!hidden(0));
        assert!(offline(1024) && offline(4096));
    }
    #[test]
    fn absent_folder_is_not_empty() {
        assert!(empty_view(Path::new(".").join("nonexistent-gd2-scan-73802").as_path()).is_err());
    }
}
