//! Installed Steam content only. No credentials, account state or Web API.
//! Manifests establish installation. The optional local appinfo cache supplies type.
use super::{
    data::{App, Library},
    wide,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use windows::{Win32::System::Registry::*, core::PCWSTR};
type Id = u32;
fn reg(root: HKEY, key: &str, name: &str) -> Option<String> {
    let k = wide(key);
    let n = wide(name);
    let mut buf = [0u16; 2048];
    let mut len = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(
            root,
            PCWSTR(k.as_ptr()),
            PCWSTR(n.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut len),
        )
        .ok()
        .ok()?;
    }
    let end = buf.iter().position(|&c| c == 0)?;
    String::from_utf16(&buf[..end])
        .ok()
        .filter(|v| !v.trim().is_empty())
}
fn uninstall(id: Id, name: &str) -> Option<String> {
    [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ]
    .iter()
    .find_map(|key| reg(HKEY_LOCAL_MACHINE, &format!(r"{key}\Steam App {id}"), name))
}
fn local(path: &Path) -> bool {
    let mut parts = path.components();
    matches!(parts.next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)))
        && path.is_absolute()
        && !parts.any(|v| matches!(v, std::path::Component::ParentDir))
}
fn root() -> Option<PathBuf> {
    reg(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")
        .or_else(|| {
            reg(
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\WOW6432Node\Valve\Steam",
                "InstallPath",
            )
        })
        .map(PathBuf::from)
        .filter(|p| local(p) && p.is_dir())
}
pub fn uri_id(path: &str) -> Option<Id> {
    let raw = path
        .strip_prefix("steam://rungameid/")
        .or_else(|| path.strip_prefix("steam://run/"))?;
    numeric(raw)
}
fn numeric(raw: &str) -> Option<Id> {
    if raw.len() > 10 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse::<Id>().ok().filter(|&id| id != 0)
}
fn short_file(path: &Path, limit: u64) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > limit {
        return None;
    }
    let mut v = Vec::new();
    file.take(limit + 1).read_to_end(&mut v).ok()?;
    if v.len() as u64 > limit {
        return None;
    }
    if v.starts_with(&[255, 254]) {
        return String::from_utf16(
            &v[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| u16::from_le_bytes([s[0], s[1]]))
                .collect::<Vec<_>>(),
        )
        .ok();
    }
    String::from_utf8(v).ok()
}
pub fn link_id(path: &str) -> Option<Id> {
    let p = Path::new(path);
    if !local(p) || !p.extension()?.eq_ignore_ascii_case("url") {
        return None;
    }
    let text = short_file(p, 65536)?;
    text.lines().find_map(|line| {
        let (k, v) = line.trim().split_once('=')?;
        if k.trim().eq_ignore_ascii_case("URL") {
            uri_id(&v.trim().to_ascii_lowercase())
        } else {
            None
        }
    })
}
// Some caches truncate a multi-frame ICO while keeping its original directory.
// A decoder can return a blank or partial frame as a successful read.
fn valid_ico(table: &[u8], length: u64) -> bool {
    let Some(header) = table.get(..6) else {
        return false;
    };
    let count = u16::from_le_bytes([header[4], header[5]]) as usize;
    if header[..4] != [0, 0, 1, 0] || !(1..=64).contains(&count) {
        return false;
    }
    let start = 6 + count * 16;
    if table.len() < start {
        return false;
    }
    table[6..start].as_chunks::<16>().0.iter().any(|entry| {
        let offset = num(entry, 12).unwrap_or(0) as u64;
        let size = num(entry, 8).unwrap_or(0) as u64;
        offset >= start as u64 && size > 0 && offset + size <= length
    })
}
fn has_ico_frame(path: &Path) -> bool {
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    let Ok(meta) = file.metadata() else {
        return false;
    };
    let mut table = Vec::new();
    file.take(6 + 16 * 64).read_to_end(&mut table).is_ok() && valid_ico(&table, meta.len())
}
pub fn icon(id: Id) -> Option<String> {
    if let Some(s) = uninstall(id, "DisplayIcon") {
        let p = PathBuf::from(s.trim().trim_end_matches(",0").trim_matches('"'));
        if local(&p)
            && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ico"))
            && p.is_file()
            && has_ico_frame(&p)
        {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    // Steam also keeps a small square JPG when no Add/Remove Programs icon exists.
    let dir = root()?.join(r"appcache\librarycache").join(id.to_string());
    fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let path = e.path();
        let stem = path.file_stem()?.to_str()?;
        if path.extension()?.eq_ignore_ascii_case("jpg")
            && stem.len() == 40
            && stem.bytes().all(|b| b.is_ascii_hexdigit())
            && e.file_type().ok()?.is_file()
        {
            Some(path.to_string_lossy().into_owned())
        } else {
            None
        }
    })
}
fn pair(line: &str) -> Option<(&str, &str)> {
    let mut s = line.trim().strip_prefix('"')?.splitn(2, '"');
    let k = s.next()?;
    let v = s.next()?.trim().strip_prefix('"')?.strip_suffix('"')?;
    Some((k, v))
}
fn field<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    s.lines()
        .filter_map(pair)
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v)
}
fn roots(steam: &Path) -> BTreeSet<PathBuf> {
    let mut libs = BTreeSet::from([steam.to_owned()]);
    for n in [
        r"steamapps\libraryfolders.vdf",
        r"config\libraryfolders.vdf",
    ] {
        if let Some(s) = short_file(&steam.join(n), 4 * 1024 * 1024) {
            for (key, val) in s.lines().filter_map(pair) {
                if !(key.eq_ignore_ascii_case("path") || key.parse::<u32>().is_ok()) {
                    continue;
                }
                let p = PathBuf::from(val.replace(r"\\", r"\"));
                if local(&p)
                    && !libs.iter().any(|b| {
                        b.to_string_lossy()
                            .replace('/', r"\")
                            .eq_ignore_ascii_case(&p.to_string_lossy())
                    })
                {
                    libs.insert(p);
                }
            }
        }
    }
    libs
}
#[derive(Default, Debug)]
struct Installed {
    title: String,
    class: String,
    localized: String,
}
fn manifest(raw: &str, id: Id) -> Option<(String, String)> {
    if numeric(field(raw, "appid")?)? != id {
        return None;
    }
    let flags = field(raw, "StateFlags")?.parse::<u32>().ok()?;
    if flags & 4 == 0 || flags & 1 != 0 {
        return None;
    }
    let folder = field(raw, "installdir")?;
    if folder.is_empty() || folder.contains(['/', '\\', ':', '\0']) || matches!(folder, "." | "..")
    {
        return None;
    }
    let label = field(raw, "name")
        .filter(|v| !v.is_empty() && !v.starts_with("appid_"))
        .unwrap_or(folder);
    Some((label.into(), folder.into()))
}
fn manifests(steam: &Path) -> BTreeMap<Id, Installed> {
    let mut apps = BTreeMap::new();
    for lib in roots(steam) {
        let dir = lib.join("steamapps");
        let Ok(list) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in list.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let Some(id) = name
                .strip_prefix("appmanifest_")
                .and_then(|s| s.strip_suffix(".acf"))
                .and_then(numeric)
            else {
                continue;
            };
            if !entry.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            let Some((title, folder)) =
                short_file(&entry.path(), 4 * 1024 * 1024).and_then(|v| manifest(&v, id))
            else {
                continue;
            };
            if dir.join("common").join(folder).is_dir() {
                apps.insert(
                    id,
                    Installed {
                        title,
                        ..Default::default()
                    },
                );
            }
        }
    }
    apps
}
fn num(b: &[u8], p: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        b.get(p..p.checked_add(4)?)?.try_into().ok()?,
    ))
}
// Only interpret common.type and common.name_localized.schinese in the KeyValues tree.
// Unknown versions and malformed chunks leave the app available for manual review.
fn metadata(bytes: &[u8], keys: &[&[u8]], item: &mut Installed) -> Option<()> {
    let mut stack: Vec<&[u8]> = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() && pos < 512 * 1024 {
        let tag = *bytes.get(pos)?;
        pos += 1;
        if tag == 8 {
            if stack.pop()? == b"common" || stack.is_empty() {
                break;
            }
            continue;
        }
        let key = *keys.get(num(bytes, pos)? as usize)?;
        pos += 4;
        match tag {
            0 => {
                if stack.len() > 32 {
                    return None;
                }
                stack.push(key);
            }
            1 => {
                let text = bytes.get(pos..)?;
                let len = text.iter().position(|v| *v == 0)?;
                if len <= 180 {
                    if stack.len() == 2 && stack[1] == b"common" && key == b"type" {
                        item.class = std::str::from_utf8(&text[..len]).ok()?.to_ascii_lowercase();
                    } else if stack.len() == 3
                        && stack[1] == b"common"
                        && stack[2] == b"name_localized"
                        && key == b"schinese"
                    {
                        item.localized = std::str::from_utf8(&text[..len]).ok()?.trim().to_string();
                    }
                }
                pos += len + 1;
            }
            2 | 3 | 4 | 6 => pos += 4,
            7 | 10 => pos += 8,
            _ => return None,
        }
    }
    Some(())
}
fn read_at(f: &mut fs::File, start: u64, size: usize, limit: usize) -> Option<Vec<u8>> {
    if size > limit || start.checked_add(size as u64)? > f.metadata().ok()?.len() {
        return None;
    }
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut b = vec![0u8; size];
    f.read_exact(&mut b).ok()?;
    Some(b)
}
fn read_shard(path: &Path, items: &mut BTreeMap<Id, Installed>) -> Option<()> {
    let mut f = fs::File::open(path).ok()?;
    let head = read_at(&mut f, 0, 44, 44)?;
    if num(&head, 0)? != 0x0756442a {
        return None;
    }
    let count = num(&head, 16)? as usize;
    let len = num(&head, 20)? as usize;
    if len != count.checked_mul(80)? {
        return None;
    }
    let index = read_at(&mut f, 44, len, 8 << 20)?;
    let mut wanted = Vec::new();
    for entry in index.as_chunks::<80>().0 {
        let id = num(entry, 0)?;
        if items.contains_key(&id) {
            wanted.push((id, num(entry, 4)? as u64, num(entry, 8)? as usize));
        }
    }
    if wanted.is_empty() {
        return Some(());
    }
    let keylen = num(&head, 28)? as usize;
    let data = read_at(&mut f, 44 + len as u64, keylen, 8 << 20)?;
    let keys = data.split(|c| *c == 0).take(250000).collect::<Vec<_>>();
    let payload = 44 + (len + keylen) as u64;
    for (id, offset, size) in wanted {
        if let Some(record) = read_at(&mut f, payload + offset, size, 16 << 20)
            && let Some(body) = record.get(20..)
            && num(body, 10) == Some(id)
        {
            let _ = metadata(body, &keys, items.get_mut(&id)?);
        }
    }
    Some(())
}
// Version 41 uses one shared string table after the entries.
fn read_legacy(path: &Path, items: &mut BTreeMap<Id, Installed>) -> Option<()> {
    let mut f = fs::File::open(path).ok()?;
    let h = read_at(&mut f, 0, 16, 16)?;
    if num(&h, 0)? != 0x07564429 {
        return None;
    }
    let table = u64::from_le_bytes(h[8..].try_into().ok()?);
    let n = f.metadata().ok()?.len().checked_sub(table)?;
    let labels = read_at(&mut f, table, n as usize, 24 << 20)?;
    let keys = labels
        .get(4..)?
        .split(|c| *c == 0)
        .take(250000)
        .collect::<Vec<_>>();
    let mut pos = 16u64;
    for _ in 0..200000 {
        if pos + 8 > table {
            break;
        }
        let head = read_at(&mut f, pos, 8, 8)?;
        let id = num(&head, 0)?;
        let size = num(&head, 4)? as usize;
        if id == 0 || size < 60 || pos + 8 + size as u64 > table {
            break;
        }
        if let Some(app) = items.get_mut(&id)
            && let Some(b) = read_at(&mut f, pos + 68, size - 60, 16 << 20)
        {
            let _ = metadata(&b, &keys, app);
        }
        pos += 8 + size as u64;
    }
    Some(())
}

#[derive(Default)]
pub struct Catalog {
    pub games: BTreeSet<String>,
    pub total: usize,
    pub apps: usize,
    pub utilities: usize,
    pub unknown: usize,
}
pub fn scan(lib: &mut Library) {
    let Some(base) = root() else {
        return;
    };
    let mut records = manifests(&base);
    if records.is_empty() {
        return;
    }
    let cache = base.join("appcache");
    if let Ok(list) = fs::read_dir(cache.join("appinfo")) {
        for entry in list.flatten().take(1024) {
            let file = entry.file_name().to_string_lossy().to_lowercase();
            if file.starts_with("appinfo_")
                && file.ends_with(".vdf")
                && entry.file_type().is_ok_and(|t| t.is_file())
            {
                let _ = read_shard(&entry.path(), &mut records);
            }
        }
    }
    if records.values().any(|v| v.class.is_empty()) {
        let _ = read_legacy(&cache.join("appinfo.vdf"), &mut records);
    }
    attach(lib, records);
}
fn attach(lib: &mut Library, records: BTreeMap<Id, Installed>) {
    let mut catalog = Catalog {
        total: records.len(),
        ..Default::default()
    };
    let mut links = BTreeMap::new();
    let mut names = BTreeMap::new();
    for (i, a) in lib.apps.iter().enumerate() {
        if let Some(id) = link_id(&a.path).or_else(|| uri_id(&a.path)) {
            links.entry(id).or_insert(i);
        } else {
            names.entry(a.title.trim().to_lowercase()).or_insert(i);
        }
    }
    for (id, entry) in records {
        let game = matches!(entry.class.as_str(), "game" | "demo");
        let category = match entry.class.as_str() {
            "game" | "demo" => "游戏",
            "application" => {
                catalog.apps += 1;
                match id {
                    431960 | 1905180 => "影音娱乐",
                    367670 | 388080 | 993090 => "游戏插件",
                    _ => "系统工具",
                }
            }
            "tool" | "dlc" | "config" | "driver" | "redistributable" => {
                catalog.utilities += 1;
                continue;
            }
            _ if id == 228980 => {
                catalog.utilities += 1;
                continue;
            }
            _ => {
                catalog.unknown += 1;
                "待分类"
            }
        };
        let title = if !entry.localized.is_empty() {
            entry.localized
        } else {
            uninstall(id, "DisplayName").unwrap_or_else(|| entry.title.clone())
        };
        let existing = links
            .get(&id)
            .copied()
            .or_else(|| names.get(&title.to_lowercase()).copied())
            .or_else(|| names.get(&entry.title.to_lowercase()).copied());
        let index = if let Some(i) = existing {
            let old = &mut lib.apps[i];
            // Keep imported manual choices. Improve ordinary shortcut guesses only.
            if old.id.starts_with("shortcut:") && (game || entry.class == "application") {
                old.category = category.into();
            }
            i
        } else {
            lib.apps.push(App {
                id: format!("steam:{id}"),
                title,
                path: format!("steam://rungameid/{id}"),
                category: category.into(),
                sub: String::new(),
                pending: true,
            });
            lib.apps.len() - 1
        };
        if game {
            catalog.games.insert(lib.apps[index].id.clone());
        }
    }
    lib.steam = catalog;
}
pub fn inspect() -> super::DResult<()> {
    let lib = Library::load()?;
    let mut prefs = super::data::Prefs::read()?;
    let s = &lib.steam;
    let linked = lib
        .apps
        .iter()
        .filter(|a| s.games.contains(&a.id) && !a.id.starts_with("steam:"))
        .count();
    let icons = lib
        .apps
        .iter()
        .filter(|a| s.games.contains(&a.id) && uri_id(&a.path).is_some_and(|id| icon(id).is_some()))
        .count();
    println!(
        "installed={} games={} apps={} tools={} unknown={} shortcuts={} added_icons={}",
        s.total,
        s.games.len(),
        s.apps,
        s.utilities,
        s.unknown,
        linked,
        icons
    );
    for i in 0..prefs.views.len() {
        prefs.scene = i;
        let shown = lib
            .apps
            .iter()
            .filter(|a| s.games.contains(&a.id) && lib.show(&prefs, a))
            .count();
        let extra = lib
            .apps
            .iter()
            .filter(|a| {
                !s.games.contains(&a.id) && lib.show(&prefs, a) && lib.category(&prefs, a) == "游戏"
            })
            .count();
        println!("scene={i} steam_games={shown} other_games={extra}");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launch_only_numeric_ids() {
        assert_eq!(uri_id("steam://rungameid/1234"), Some(1234));
        for url in [
            "steam://run/1 foo",
            "steam://rungameid/0",
            "steam://run/+1",
            "steam://run/12/",
            "steam://install/3",
            "steam://run/999999999999",
        ] {
            assert!(uri_id(url).is_none())
        }
    }
    #[test]
    fn truncated_icon_uses_local_backup() {
        let mut b = vec![0; 22];
        b[2] = 1;
        b[4] = 1;
        b[14] = 80;
        b[18] = 22;
        assert!(!valid_ico(&b, 101));
        assert!(valid_ico(&b, 102));
        assert!(!valid_ico(&b[..12], 102));
    }
    #[test]
    fn installed_records_only() {
        let raw = "\"appid\" \"42\"\n\"name\" \"appid_42\"\n\"StateFlags\" \"4\"\n\"installdir\" \"Example\"";
        assert_eq!(manifest(raw, 42).unwrap().0, "Example");
        assert!(manifest(raw, 43).is_none());
        assert!(manifest(&raw.replace("Example", r"..\other"), 42).is_none());
        assert!(manifest(&raw.replace("\"4\"", "\"2\""), 42).is_none());
    }
    #[test]
    fn known_type_is_not_a_title_guess() {
        let mut lib = Library::default();
        lib.apps.push(App {
            id: "old".into(),
            path: "steam://rungameid/40".into(),
            title: "Old label".into(),
            category: "游戏".into(),
            sub: "".into(),
            pending: false,
        });
        let mut items = BTreeMap::new();
        for (id, kind) in [
            (40, "game"),
            (41, "game"),
            (42, "application"),
            (43, "tool"),
            (44, ""),
        ] {
            items.insert(
                id,
                Installed {
                    title: id.to_string(),
                    class: kind.into(),
                    localized: id.to_string(),
                },
            );
        }
        attach(&mut lib, items);
        assert_eq!(lib.steam.games.len(), 2);
        assert_eq!(lib.apps.len(), 4);
        assert_eq!(lib.apps[0].id, "old");
        assert!(lib.apps[1].pending);
        assert_eq!(lib.apps[3].category, "待分类");
    }
    #[test]
    fn cache_reader_ignores_unrelated_strings() {
        let mut item = Installed::default();
        let keys: &[&[u8]] = &[b"appinfo", b"common", b"type", b"name"];
        let bytes =
            b"\0\0\0\0\0\0\x01\0\0\0\x01\x03\0\0\0Game\0\x01\x02\0\0\0Application\0\x08\x08";
        metadata(bytes, keys, &mut item).unwrap();
        assert_eq!(item.class, "application");
        assert!(metadata(b"\0\xff\x00\x00\x00", keys, &mut item).is_none());
    }
}
