//! Local, opt-in discovery. Notes may select a file already enumerated in
//! the package. They never supply a command, arguments or an external path.
use super::{DResult, data::*, wide};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Component, Path, PathBuf, Prefix},
};
use windows::{
    Win32::{
        Globalization::{MB_ERR_INVALID_CHARS, MultiByteToWideChar},
        Storage::FileSystem::GetDriveTypeW,
        System::Com::*,
        UI::Shell::*,
    },
    core::{Interface, PCWSTR},
};

const DEPTH: usize = 6;
const LIMIT: usize = 12000;
const MAX_NOTES: usize = 32;
const MAX_SIZE: u64 = 96 * 1024;
pub const MAX_ROOTS: usize = 32;

#[derive(Debug, Default, Clone, Serialize)]
pub struct Report {
    pub root: String,
    pub items: Vec<Found>,
    pub skipped: usize,
    pub ambiguous: Vec<String>,
    pub truncated: bool,
    pub unavailable: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct Found {
    pub title: String,
    pub path: String,
    pub why: String,
    pub existing: bool,
    #[serde(serialize_with = "opaque_id")]
    pub id: String,
}
fn opaque_id<S: serde::Serializer>(id: &str, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&super::control::opaque(id))
}
fn key(s: &str) -> String {
    s.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}
fn skip(meta: &fs::Metadata) -> bool {
    meta.file_attributes() & (2 | 4 | 1024 | 4096 | 0x40000 | 0x400000) != 0
}
pub fn validate(raw: &str) -> DResult<String> {
    let p = Path::new(raw);
    let Some(Component::Prefix(prefix)) = p.components().next() else {
        return Err("请选择本机文件夹".into());
    };
    let Prefix::Disk(d) = prefix.kind() else {
        return Err("不支持网络目录或设备路径".into());
    };
    let drive = [d as u16, 58, 92, 0];
    if !p.is_absolute()
        || p.parent().is_none()
        || !matches!(unsafe { GetDriveTypeW(PCWSTR(drive.as_ptr())) }, 2 | 3 | 6)
        || p.components().any(|v| matches!(v, Component::ParentDir))
        || raw.contains('\0')
    {
        return Err("请选择本地磁盘下的具体目录".into());
    }
    for part in p.ancestors().take_while(|v| v.parent().is_some()) {
        let m = fs::symlink_metadata(part)?;
        if !m.is_dir() || m.file_attributes() & (1024 | 4096) != 0 {
            return Err("跳过链接、重解析点和离线目录".into());
        }
    }
    Ok(p.components()
        .collect::<PathBuf>()
        .to_string_lossy()
        .into_owned())
}
pub fn add(roots: &mut BTreeSet<String>, raw: &str) -> DResult<()> {
    let root = validate(raw)?;
    if roots.len() >= MAX_ROOTS {
        return Err("最多添加 32 个扫描目录".into());
    }
    let k = key(&root);
    if roots.iter().any(|s| {
        let a = key(s);
        Path::new(&k).starts_with(&a) || Path::new(&a).starts_with(&k)
    }) {
        return Err("目录已添加，或与已选目录重叠。".into());
    }
    roots.insert(root);
    Ok(())
}
fn ignore_dir(s: &str) -> bool {
    matches!(
        s,
        "_commonredist"
            | "redist"
            | "redistributables"
            | "engine"
            | "prereq"
            | "prerequisites"
            | "installer"
            | "support"
            | "__installer"
            | "node_modules"
            | "mods"
            | "~mods"
            | "tmpdownload"
            | "temp"
            | "tmp"
            | "update"
            | "updates"
            | "backup"
            | "cache"
            | "logs"
            | "saved"
            | "crashreporter"
            | "thirdparty"
            | "__pycache__"
            | "data"
            | "content"
            | "assets"
            | "plugins"
            | "windows"
            | "windowsapps"
            | "system32"
            | "programdata"
            | "appdata"
            | "recycle.bin"
            | "system volume information"
    ) || s.starts_with("mods_")
        || s.starts_with('.')
        || s.starts_with('$')
        || s.contains("备份")
        || s.contains("待删")
}
fn auxiliary(stem: &str) -> bool {
    let s = stem.to_lowercase();
    noise(&s)
        || [
            "setup",
            "install",
            "unins",
            "uninstall",
            "updater",
            "updatehelper",
            "crashreport",
            "crashpad",
            "crashhandler",
            "redist",
            "prereq",
            "dxsetup",
            "vcredist",
            "vc_redist",
            "repair",
            "patcher",
            "bootstrapper",
            "reporter",
            "sidecar",
            "validator",
            "smoke-app",
            "-cli",
            "helper",
            "service",
            "benchmark",
            "easyanticheat",
            "unrealcefsubprocess",
            "squirrel",
            "autohotkey",
            "卸载",
            "更新程序",
            "运行库",
            "修复工具",
            "安装包",
            "安装程序",
            "补丁工具",
        ]
        .iter()
        .any(|v| s.contains(v))
        || matches!(
            s.as_str(),
            "update"
                | "patch"
                | "cmd"
                | "powershell"
                | "pwsh"
                | "msiexec"
                | "wscript"
                | "cscript"
                | "rundll32"
                | "regsvr32"
                | "conhost"
                | "reg"
                | "mshta"
                | "console"
                | "adb"
                | "fastboot"
                | "ffmpeg"
                | "ffprobe"
                | "python"
                | "pythonw"
                | "java"
                | "javaw"
                | "7z"
                | "7za"
                | "unrar"
                | "unrealpak"
                | "unitycrashhandler64"
        )
}
fn note_file(s: &str) -> bool {
    (s.ends_with(".txt") || s.ends_with(".md") || s.ends_with(".nfo"))
        && [
            "启动说明",
            "游戏启动",
            "启动路径",
            "运行说明",
            "启动游戏",
            "readme",
            "read me",
            "launch",
            "how to play",
        ]
        .iter()
        .any(|k| s.contains(k))
}
fn decode(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        let units = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| {
                if bytes[0] == 255 {
                    u16::from_le_bytes([b[0], b[1]])
                } else {
                    u16::from_be_bytes([b[0], b[1]])
                }
            })
            .collect::<Vec<_>>();
        return String::from_utf16_lossy(&units);
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.trim_start_matches('\u{feff}').to_owned();
    }
    let mut buf = vec![0u16; bytes.len()];
    let n = unsafe { MultiByteToWideChar(936, MB_ERR_INVALID_CHARS, bytes, Some(&mut buf)) };
    String::from_utf16_lossy(&buf[..n as usize])
}
fn read_note(p: &Path) -> Option<String> {
    let mut buf = Vec::new();
    fs::File::open(p)
        .ok()?
        .take(MAX_SIZE + 1)
        .read_to_end(&mut buf)
        .ok()?;
    if buf.len() as u64 > MAX_SIZE {
        return None;
    }
    Some(decode(&buf))
}
fn named(text: &str, package: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(package) else {
        return false;
    };
    let rel = key(&relative.to_string_lossy());
    let pkg = package
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    text.lines().take(800).any(|s| {
        if s.len() > 1024
            || !s
                .as_bytes()
                .windows(4)
                .any(|v| v.eq_ignore_ascii_case(b".exe"))
        {
            return false;
        }
        let line = s.to_lowercase().replace('/', "\\").replace('`', "");
        if ![
            "启动",
            "运行",
            "打开",
            "双击",
            "launch",
            "open ",
            "run ",
            "double-click",
        ]
        .iter()
        .any(|k| line.contains(k))
            || [
                "不要", "禁止", "勿用", "do not", "don't", ":\\", "\\\\", "..\\", "%", "|", "&",
                ";", "<", ">",
            ]
            .iter()
            .any(|k| line.contains(k))
        {
            return false;
        }
        let Some(end) = line.find(".exe") else {
            return false;
        };
        let (prefix, tail) = line.split_at(end + 4);
        if tail.contains(".exe")
            || tail.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '\\')
            || tail.starts_with('.') && tail.chars().nth(1).is_some_and(|c| c.is_alphanumeric())
        {
            return false;
        }
        if tail
            .trim_matches(|v: char| v.is_whitespace() || "\"'。.,，!）)".contains(v))
            .starts_with('-')
        {
            return false;
        }
        let trimmed = prefix.trim_start_matches(|v: char| v.is_whitespace() || "*-•".contains(v));
        let after = trimmed
            .rsplit(['：', ':', '='])
            .next()
            .unwrap_or_default()
            .trim_start();
        if after.starts_with("\\\\") || after.starts_with("..") {
            return false;
        }
        let clean = after
            .trim_start_matches(['"', '\''])
            .trim_start_matches(".\\")
            .trim_start_matches('\\');
        if (clean == rel || clean == format!("{pkg}\\{rel}")) && after != trimmed {
            return true;
        }
        if rel.contains('\\') || after.contains('\\') {
            return false;
        }
        prefix.strip_suffix(&rel).is_some_and(|before| {
            let before = before.trim_end_matches(['"', '\'']).trim_end();
            [
                "打开",
                "启动",
                "运行",
                "双击",
                "launch",
                "open",
                "run",
                "double-click",
            ]
            .iter()
            .any(|k| before.ends_with(k))
        })
    })
}
fn stem(p: &Path) -> String {
    p.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}
fn display(path: &Path, package: &Path) -> String {
    let s = stem(path);
    let l = s.to_lowercase();
    let base = package.file_name().unwrap_or_default().to_string_lossy();
    let bare = l
        .strip_suffix("-win64-shipping")
        .or_else(|| l.strip_suffix("-win32-shipping"))
        .unwrap_or(&l);
    if l.contains("-shipping")
        || matches!(
            bare,
            "launcher" | "game" | "start" | "main" | "modmanager" | "app"
        )
        || base.to_lowercase().replace(' ', "") == bare
    {
        return base.into_owned();
    }
    s
}
#[derive(Default)]
struct Inventory {
    notes: Vec<PathBuf>,
    exes: Vec<PathBuf>,
    visited: usize,
    skipped: usize,
    truncated: bool,
}
impl Inventory {
    fn walk(&mut self, folder: &Path, depth: usize) {
        if self.visited >= LIMIT {
            self.truncated = true;
            return;
        }
        let Ok(entries) = fs::read_dir(folder) else {
            self.skipped += 1;
            return;
        };
        let mut dirs = Vec::new();
        for entry in entries {
            if self.visited >= LIMIT {
                self.truncated = true;
                break;
            }
            self.visited += 1;
            let Ok(entry) = entry else {
                self.skipped += 1;
                continue;
            };
            let s = entry.file_name().to_string_lossy().to_lowercase();
            let Ok(t) = entry.file_type() else {
                continue;
            };
            if !t.is_dir() && !s.ends_with(".exe") && !note_file(&s) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if skip(&meta) {
                continue;
            }
            if meta.is_dir() {
                if !ignore_dir(&s) {
                    if depth < DEPTH {
                        dirs.push(entry.path());
                    } else {
                        self.truncated = true;
                    }
                }
            } else if meta.is_file() && s.ends_with(".exe") && !auxiliary(&stem(&entry.path())) {
                if self.exes.len() < 512 {
                    self.exes.push(entry.path());
                } else {
                    self.truncated = true;
                }
            } else if note_file(&s) && meta.len() <= MAX_SIZE {
                if self.notes.len() < MAX_NOTES {
                    self.notes.push(entry.path());
                } else {
                    self.truncated = true;
                }
            }
        }
        dirs.sort();
        for p in dirs {
            self.walk(&p, depth + 1);
            if self.truncated && self.visited >= LIMIT {
                break;
            }
        }
    }
}

pub fn working_dir(path: &str) -> DResult<String> {
    let p = Path::new(path);
    let dir = validate(&p.parent().ok_or("找不到程序目录")?.to_string_lossy())?;
    if skip(&fs::symlink_metadata(p)?)
        || !Prefs::read()?
            .portable_roots
            .iter()
            .any(|root| Path::new(&key(path)).starts_with(key(root)))
    {
        return Err("入口已变化，请重新扫描".into());
    }
    Ok(dir)
}
fn target(path: &str) -> Option<String> {
    if path.to_lowercase().ends_with(".exe") {
        return Some(key(path));
    }
    if !path.to_lowercase().ends_with(".lnk") {
        return None;
    }
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        persist.Load(PCWSTR(wide(path).as_ptr()), STGM_READ).ok()?;
        let mut b = [0u16; 4096];
        // Read the saved local target, never Resolve or execute the shortcut.
        link.GetPath(&mut b, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        let end = b.iter().position(|c| *c == 0)?;
        let val = String::from_utf16(&b[..end]).ok()?;
        (!val.is_empty()).then(|| key(&val))
    }
}
fn bin_root<'a>(path: &'a Path, root: &'a Path) -> &'a Path {
    let mut dir = path.parent().unwrap_or(root);
    while dir != root
        && dir.file_name().is_some_and(|v| {
            matches!(
                v.to_string_lossy().to_lowercase().as_str(),
                "bin" | "binaries" | "win64" | "win32" | "x64" | "x86" | "release" | "windows"
            )
        })
    {
        dir = dir.parent().unwrap_or(root);
    }
    if stem(path).to_lowercase().ends_with("-shipping") && dir != root {
        let parent = dir.parent().unwrap_or(root);
        if parent != root
            || parent.file_name().is_some_and(|v| {
                v.to_string_lossy().to_lowercase().replace(' ', "")
                    == dir
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase()
            })
        {
            dir = parent;
        }
    }
    dir
}
fn inspect(root: &Path) -> (Report, Vec<(PathBuf, PathBuf, String)>) {
    let mut report = Report {
        root: root.to_string_lossy().into_owned(),
        ..Default::default()
    };
    if validate(&report.root).is_err() {
        report.unavailable = true;
        return (report, vec![]);
    }
    let mut inv = Inventory::default();
    inv.walk(root, 0);
    report.skipped = inv.skipped;
    report.truncated = inv.truncated;
    inv.notes.sort_by_key(|n| {
        (
            n.components().count(),
            !n.to_string_lossy().contains("启动"),
            n.clone(),
        )
    });
    inv.exes.sort();
    let mut chosen = Vec::new();
    let mut handled = Vec::<PathBuf>::new();
    for note in inv.notes {
        let Some(dir) = note.parent() else {
            continue;
        };
        if handled.iter().any(|base| dir.starts_with(base)) {
            continue;
        }
        let Some(body) = read_note(&note) else {
            continue;
        };
        let hits = inv
            .exes
            .iter()
            .filter(|f| named(&body, dir, f))
            .collect::<Vec<_>>();
        let strict = note
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .contains("启动");
        if hits.len() == 1 {
            let hit = hits[0];
            chosen.push((
                hit.clone(),
                dir.to_owned(),
                note.file_name().unwrap().to_string_lossy().to_string(),
            ));
            handled.push(dir.to_owned());
        } else if strict || hits.len() > 1 {
            report.ambiguous.push(dir.to_string_lossy().into_owned());
            handled.push(dir.to_owned());
        }
    }
    let mut groups: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for f in inv.exes {
        if handled.iter().any(|base| f.starts_with(base)) {
            continue;
        }
        let dir = bin_root(&f, root);
        groups.entry(dir.to_owned()).or_default().push(f);
    }
    for (dir, files) in groups {
        let norm = |s: &str| s.to_lowercase().replace([' ', '_', '-'], "");
        let name = norm(&dir.file_name().unwrap_or_default().to_string_lossy());
        let score = |f: &Path| {
            let raw = stem(f).to_lowercase();
            if raw.ends_with("-win64-shipping") {
                6
            } else if raw.ends_with("-shipping") {
                5
            } else if norm(&raw) == name {
                4
            } else if raw.starts_with("启动")
                || matches!(raw.as_str(), "launcher" | "game" | "modmanager" | "main")
            {
                3
            } else if f.parent() == Some(&dir) {
                2
            } else {
                1
            }
        };
        let best = files.iter().map(|f| score(f)).max().unwrap_or_default();
        let finalists = files
            .iter()
            .filter(|f| score(f) == best)
            .collect::<Vec<_>>();
        if finalists.len() != 1 {
            report.ambiguous.push(dir.to_string_lossy().into_owned());
            continue;
        }
        let file = finalists[0];
        if chosen.iter().any(|(_, parent, _)| {
            dir.strip_prefix(parent).is_ok_and(|sub| {
                parent != root
                    || sub.components().next().is_some_and(|s| {
                        matches!(
                            s.as_os_str().to_string_lossy().to_lowercase().as_str(),
                            "bin"
                                | "binaries"
                                | "tools"
                                | "resources"
                                | "lib"
                                | "modules"
                                | "extras"
                        )
                    })
            })
        }) {
            continue;
        }
        let why = if best >= 5 {
            "游戏发布程序"
        } else if best == 4 {
            "同名主程序"
        } else if best == 3 {
            "启动器"
        } else {
            "独立程序"
        };
        chosen.push((file.clone(), dir, why.to_owned()));
    }
    chosen.sort_by_key(|(p, _, _)| p.clone());
    (report, chosen)
}
pub fn scan(lib: &mut Library, roots: &BTreeSet<String>) {
    lib.portable.clear();
    lib.apps.retain(|a| !a.id.starts_with("portable:"));
    if roots.is_empty() {
        return;
    }
    let mut existing = BTreeMap::new();
    for (i, a) in lib.apps.iter().enumerate() {
        if let Some(k) = target(&a.path) {
            existing.entry(k).or_insert(i);
        }
    }
    for root in roots.iter().take(MAX_ROOTS) {
        let (mut report, hits) = inspect(Path::new(root));
        for (path, package, why) in hits {
            let raw = path.to_string_lossy().to_string();
            let k = key(&raw);
            let old = existing.get(&k).copied();
            let i = if let Some(index) = old {
                index
            } else {
                let title = display(&path, &package);
                let lower = raw.to_lowercase();
                let category = if stem(&path).to_lowercase().ends_with("-shipping")
                    || lower.contains("\\games\\")
                {
                    "游戏"
                } else if lower.contains("modmanager")
                    || lower.contains("mod manager")
                    || lower.contains("mod盒子")
                {
                    "游戏插件"
                } else {
                    guess(&title)
                };
                let i = lib.apps.len();
                existing.insert(k.clone(), i);
                lib.apps.push(App {
                    id: format!("portable:{k}"),
                    sub: super::discover::suggest_sub(category, &title).into(),
                    title,
                    path: raw.clone(),
                    category: category.into(),
                    pending: true,
                });
                i
            };
            let app = &lib.apps[i];
            report.items.push(Found {
                title: app.title.clone(),
                id: app.id.clone(),
                path: raw,
                why,
                existing: old.is_some(),
            });
        }
        lib.portable.push(report);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn game_paths_are_local_and_relative() {
        let root = Path::new(r"D:\Games\North");
        let game = root.join(r"Project\Binaries\Win64\North-Win64-Shipping.exe");
        assert!(named(
            r"游戏启动路径：\Project\Binaries\Win64\North-Win64-Shipping.exe",
            root,
            &game
        ));
        assert!(named(
            r"游戏启动路径：North\Project\Binaries\Win64\North-Win64-Shipping.exe",
            root,
            &game
        ));
        assert!(!named(
            r"游戏启动路径：..\Project\Binaries\Win64\North-Win64-Shipping.exe",
            root,
            &game
        ));
        for line in [
            r"运行 D:\Other\play.exe",
            r"运行 ..\play.exe",
            r"打开 \\remote\play.exe",
            r"打开 play.exe & exit",
            r"不要启动 play.exe",
            r"打开 play.exe --script",
            r"打开 play.exe.bak",
            r"打开 play.exe 或 editor.exe",
        ] {
            assert!(!named(line, root, &root.join("play.exe")), "{line}");
        }
    }
    #[test]
    fn encodings_and_short_readmes() {
        assert_eq!(decode(&[0xc6, 0xf4, 0xb6, 0xaf]), "启动");
        let data = "\u{feff}启动"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        assert_eq!(decode(&data), "启动");
        let root = Path::new(r"D:\Tools");
        assert!(named(
            "Unpack, then run editor.exe.",
            root,
            &root.join("Editor.exe")
        ));
        assert!(named(
            "2. 双击 `启动小工具.exe`。",
            root,
            &root.join("启动小工具.exe")
        ));
        assert!(!named(
            "- 启动器.exe — legacy",
            root,
            &root.join("启动器.exe")
        ));
    }
    #[test]
    fn never_scan_drive_or_network() {
        for path in [r"D:\", r"\\example\share", r"C:relative", r"D:\A\..\B", ""] {
            assert!(validate(path).is_err());
        }
        assert!(ignore_dir("mods_01"));
        assert!(
            [
                "Updater",
                "CrashReportClient",
                "VC_redist",
                "Setup64",
                "tool-cli"
            ]
            .iter()
            .all(|f| auxiliary(f))
        );
    }
    #[test]
    fn opt_in_pending_dedup_and_removal() {
        let root = std::env::temp_dir().join(format!(
            "GridDesk-fixture-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let create = |name: &str, data: &str| {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, data).unwrap();
            path
        };
        let primary = create(r"North\Game\Binaries\Win64\North-Win64-Shipping.exe", "");
        create(r"North\North.exe", "");
        create(
            r"North\游戏启动说明.txt",
            r"游戏启动路径：\Game\Binaries\Win64\North-Win64-Shipping.exe",
        );
        create(r"Tool Box\ToolBox.exe", "");
        create(r"Tool Box\bin\worker\Worker.exe", "");
        create(r"Tool Box\Updater.exe", "");
        create(r"Unsure\one.exe", "");
        create(r"Unsure\two.exe", "");
        create(r"Missing\Other.exe", "");
        create(r"Missing\启动说明.txt", "运行 absent.exe");
        let mut p = Prefs::default();
        add(&mut p.portable_roots, &root.to_string_lossy()).unwrap();
        assert!(add(&mut p.portable_roots, &root.join("North").to_string_lossy()).is_err());
        let mut lib = Library {
            scenes: vec![Scene::default(), Scene::default()],
            ..Default::default()
        };
        lib.apps.push(App {
            title: "Custom name".into(),
            id: "known".into(),
            path: primary.to_string_lossy().into_owned(),
            category: "游戏".into(),
            pending: false,
            sub: String::new(),
        });
        scan(&mut lib, &p.portable_roots);
        assert_eq!(lib.apps.len(), 2);
        assert_eq!(lib.portable[0].ambiguous.len(), 2);
        assert_eq!(
            lib.portable[0].items.iter().filter(|f| f.existing).count(),
            1
        );
        let item = lib.apps.last().unwrap();
        assert_eq!(item.title, "Tool Box");
        assert!(item.pending && !lib.show(&p, item));
        p.choose(&item.id, true);
        scan(&mut lib, &p.portable_roots);
        assert!(lib.show(&p, &lib.apps[1]));
        scan(&mut lib, &BTreeSet::new());
        assert_eq!(lib.apps.len(), 1);
        assert!(primary.is_file());
        fs::remove_dir_all(&root).unwrap();
    }
}
