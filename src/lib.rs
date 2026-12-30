//! GridDesk 2.0. Virtual grouping only. No archive, move or deletion API.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
pub mod scan;
pub const SCHEMA: &str = "griddesk.virtual.v1";
pub const LIMIT: usize = 50_000;
pub const MAX_JSON: usize = 16 * 1024 * 1024;
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Desktop,
    Downloads,
    Pictures,
    Screenshots,
    Music,
    Videos,
}
pub const DEFAULT_SOURCES: [Source; 2] = [Source::Desktop, Source::Downloads];
pub const SOURCES: [Source; 6] = [
    Source::Desktop,
    Source::Downloads,
    Source::Pictures,
    Source::Screenshots,
    Source::Music,
    Source::Videos,
];
impl Source {
    pub fn key(self) -> &'static str {
        [
            "desktop",
            "downloads",
            "pictures",
            "screenshots",
            "music",
            "videos",
        ][self as usize]
    }
    pub fn label(self) -> &'static str {
        ["桌面", "下载", "图片库", "屏幕截图", "音乐库", "视频库"][self as usize]
    }
    pub fn parse(k: &str) -> Option<Self> {
        SOURCES.into_iter().find(|s| s.key() == k)
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Document,
    Folder,
    Image,
    Package,
    Archive,
    Audio,
    Video,
    Shortcut,
    Other,
}
pub const KINDS: [Kind; 9] = [
    Kind::Document,
    Kind::Folder,
    Kind::Image,
    Kind::Package,
    Kind::Archive,
    Kind::Audio,
    Kind::Video,
    Kind::Shortcut,
    Kind::Other,
];
impl Kind {
    pub fn key(self) -> &'static str {
        [
            "document", "folder", "image", "package", "archive", "audio", "video", "shortcut",
            "other",
        ][self as usize]
    }
    pub fn label(self) -> &'static str {
        [
            "文档",
            "文件夹",
            "图片",
            "安装包",
            "压缩包",
            "音频",
            "视频",
            "快捷方式",
            "其他文件",
        ][self as usize]
    }
    pub fn parse(k: &str) -> Option<Self> {
        KINDS.into_iter().find(|s| s.key() == k)
    }
    pub fn classify(name: &str, dir: bool) -> Self {
        if dir {
            return Self::Folder;
        }
        match ext(name).as_str() {
            "exe" | "msi" | "msix" | "appx" | "msixbundle" | "appxbundle" | "com" | "msp"
            | "appinstaller" => Self::Package,
            "lnk" | "url" | "appref-ms" => Self::Shortcut,
            "markdown" | "mdx" | "htm" | "mhtml" | "docm" | "dotx" | "pptm" | "pps" | "ppsx"
            | "dps" | "et" | "xlsm" | "odt" | "odp" | "ods" | "pdf" | "doc" | "docx" | "xlsx"
            | "xls" | "ppt" | "pptx" | "md" | "txt" | "rtf" | "csv" | "dta" | "caj" | "sav"
            | "ipynb" | "r" | "py" | "do" | "tex" | "json" | "wps" | "html" | "epub" | "tsv"
            | "ofd" | "xps" | "pages" | "key" | "numbers" => Self::Document,
            "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "tif" | "tiff" | "avif"
            | "heic" | "heif" | "jxl" | "dng" | "ico" => Self::Image,
            "zip" | "rar" | "7z" | "gz" | "tgz" | "tar" | "bz2" | "xz" | "zst" | "iso" | "cab" => {
                Self::Archive
            }
            "mp3" | "aac" | "m4a" | "wma" | "wav" | "flac" | "ogg" | "opus" | "amr" | "aiff"
            | "ape" => Self::Audio,
            "mp4" | "avi" | "mkv" | "webm" | "wmv" | "m4v" | "mov" | "rmvb" | "flv" | "mpg"
            | "mpeg" | "3gp" => Self::Video,
            _ => Self::Other,
        }
    }
}
pub fn ext(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn safe_name(n: &str, len: usize) -> bool {
    !n.trim().is_empty()
        && !matches!(n, "." | "..")
        && n.encode_utf16().count() <= len
        && !n.contains(['\\', '/', ':', '?', '*', '"', '<', '>', '|'])
        && !n
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
pub fn valid_group(n: &str) -> bool {
    n.trim() == n && safe_name(n, 32)
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub source: Source,
    pub name: String,
    pub kind: Kind,
    pub group: String,
    pub size_bytes: Option<u64>,
    pub modified_unix: Option<u64>,
}
impl Entry {
    // This is an opaque local display ID, never a filesystem address or authority.
    fn key(source: Source, name: &str) -> String {
        let n = name.bytes().fold(0xcbf29ce484222325_u64, |acc, c| {
            (acc ^ u64::from(c)).wrapping_mul(0x100000001b3)
        });
        format!("{}-{n:016x}", source.key())
    }
    pub fn new(
        source: Source,
        name: String,
        dir: bool,
        size_bytes: Option<u64>,
        modified_unix: Option<u64>,
    ) -> Self {
        let kind = Kind::classify(&name, dir);
        let id = Self::key(source, &name);
        Self {
            id,
            source,
            name,
            kind,
            group: kind.label().to_string(),
            size_bytes: if dir { None } else { size_bytes },
            modified_unix,
        }
    }
    pub fn days(&self, as_of: u64) -> Option<u64> {
        self.modified_unix.map(|m| as_of.saturating_sub(m) / 86400)
    }
    pub fn is_recent(&self, as_of: u64, days: u64) -> bool {
        self.days(as_of).is_some_and(|d| d < days)
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Skipped {
    pub hidden_or_temporary: u64,
    pub links_or_offline: u64,
    pub empty_media_folders: u64,
    pub unreadable: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub schema: String,
    pub demo: bool,
    pub as_of_unix: u64,
    pub sources: Vec<Source>,
    pub skipped: Skipped,
    pub items: Vec<Entry>,
}
impl Catalog {
    pub fn new(sources: Vec<Source>, demo: bool) -> Self {
        Self {
            schema: SCHEMA.into(),
            demo,
            as_of_unix: if demo { 1800000000 } else { now() },
            sources,
            skipped: Skipped::default(),
            items: vec![],
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != SCHEMA
            || self.items.len() > LIMIT
            || self.sources.is_empty()
            || self.sources.iter().collect::<BTreeSet<_>>().len() != self.sources.len()
        {
            return Err("无法识别的方案格式、来源重复或条目过多".into());
        }
        let mut keys = BTreeSet::new();
        for row in &self.items {
            if !self.sources.contains(&row.source)
                || !safe_name(&row.name, 255)
                || !valid_group(&row.group)
                || row.kind != Kind::classify(&row.name, row.kind == Kind::Folder)
                || (row.kind == Kind::Folder && row.size_bytes.is_some())
                || row.id != Entry::key(row.source, &row.name)
                || !keys.insert(&row.id)
            {
                return Err("方案含异常条目、未知来源或重复 ID".into());
            }
        }
        Ok(())
    }
    pub fn from_file(p: &Path) -> Result<Self, String> {
        if !p
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("json"))
        {
            return Err("请选择 .json 格式的方案".into());
        }
        let f = fs::File::open(p).map_err(|_| "无法读取指定的方案")?;
        if !f
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= MAX_JSON as u64)
        {
            return Err("仅支持 16 MiB 以内的 JSON 文件".into());
        }
        Self::read(f)
    }
    pub fn read(reader: impl Read) -> Result<Self, String> {
        let mut buf = vec![];
        reader
            .take(MAX_JSON as u64 + 1)
            .read_to_end(&mut buf)
            .map_err(|_| "方案读取失败")?;
        if buf.len() > MAX_JSON {
            return Err("方案大于 16 MiB".into());
        }
        let c: Self = serde_json::from_slice(buf.strip_prefix(&[239, 187, 191]).unwrap_or(&buf))
            .map_err(|e| format!("JSON 方案格式错误，第 {} 行第 {} 列", e.line(), e.column()))?;
        c.validate()?;
        Ok(c)
    }
    pub fn regroup(&mut self, ids: &[String], group: &str) -> Result<usize, String> {
        let wanted = ids.iter().map(String::as_str).collect::<BTreeSet<_>>();
        if !valid_group(group) || ids.is_empty() || wanted.len() != ids.len() {
            return Err("请给出不重复的 ID 和有效分组名（最多 32 个 UTF-16 单元）".into());
        }
        if self
            .items
            .iter()
            .filter(|e| wanted.contains(e.id.as_str()))
            .count()
            != ids.len()
        {
            return Err("方案内找不到指定 ID，未改动".into());
        }
        for e in &mut self.items {
            if wanted.contains(e.id.as_str()) {
                e.group = group.to_owned();
            }
        }
        Ok(ids.len())
    }
    /// Compare snapshots by stable identifiers. Discarded or injected rows fail the review.
    pub fn changed_groups(&self, base: &Self) -> Result<Vec<&Entry>, String> {
        self.validate()?;
        base.validate()?;
        if self.demo != base.demo
            || self.as_of_unix != base.as_of_unix
            || self.sources != base.sources
            || self.skipped != base.skipped
            || self.items.len() != base.items.len()
        {
            return Err("两份方案的盘点范围、时间或条目数不一致".into());
        }
        let original = base
            .items
            .iter()
            .map(|e| (e.id.as_str(), e))
            .collect::<BTreeMap<_, _>>();
        let mut changes = vec![];
        for current in &self.items {
            let Some(before) = original.get(current.id.as_str()) else {
                return Err("变更方案中有未知条目".into());
            };
            if current.source != before.source
                || current.name != before.name
                || current.kind != before.kind
                || current.size_bytes != before.size_bytes
                || current.modified_unix != before.modified_unix
            {
                return Err("除分组名称外，条目元数据也发生了变化".into());
            }
            if before.group != current.group {
                changes.push(current);
            }
        }
        Ok(changes)
    }
    pub fn repeated_names(&self) -> BTreeSet<String> {
        let mut counts = BTreeMap::new();
        for e in &self.items {
            *counts.entry(e.name.to_lowercase()).or_insert(0usize) += 1;
        }
        counts
            .into_iter()
            .filter_map(|(k, v)| (v > 1).then_some(k))
            .collect()
    }
    pub fn demo() -> Self {
        let mut c = Self::new(DEFAULT_SOURCES.to_vec(), true);
        for (src, dirs, files) in [
            (
                Source::Desktop,
                3,
                "今天要交 课程资料 会议记录 说明书.pdf 讲稿.docx 预算.xlsx 课堂展示.pptx 笔记.md 样图.jpg 录音.wav 新建链接.lnk",
            ),
            (
                Source::Downloads,
                2,
                "培训材料 图标素材 说明书.pdf 阅读清单.md 消息.html 计划.docx 讲义.pdf 对照表.xlsx 参考.png 海报.webp 图片集.zip 工具.exe 安装程序.msi 视频.mp4 样本.bin",
            ),
        ] {
            for (i, name) in files.split_ascii_whitespace().enumerate() {
                c.items.push(Entry::new(
                    src,
                    name.to_owned(),
                    i < dirs,
                    Some((i as u64 + 1) * 201245),
                    Some(c.as_of_unix - (i as u64 * 23750)),
                ));
            }
        }
        c
    }
}
pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    if bytes.len() > MAX_JSON
        || !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("json"))
        || !path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|x| safe_name(x, 255))
    {
        return Err(io::Error::other(
            "请使用新的 .json 文件名，方案最大为 16 MiB",
        ));
    }
    let mut f = fs::File::create_new(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_desktop_rules() {
        for name in [
            "论文.md",
            "论文.DoCx",
            "备忘.PPT",
            "本地.HTmL",
            "小结.pdf",
            "计划.xlsx",
            "研究.caj",
            "数据.dta",
            "笔记.mdx",
            "文字.WPS",
        ] {
            assert_eq!(Kind::classify(name, false), Kind::Document);
        }
        for suffix in ["exe", "MSI", "msix", "appxbundle", "msp", "appx"] {
            assert_eq!(
                Kind::classify(&format!("setup.{suffix}"), false),
                Kind::Package
            );
        }
        assert_eq!(Kind::classify("looks.exe", true), Kind::Folder);
        assert_eq!(Kind::classify("Word.lnk", false), Kind::Shortcut);
        assert_eq!(Kind::classify("4.7Z", false), Kind::Archive);
        assert_eq!(Kind::classify("v.WEBP", false), Kind::Image);
        assert_eq!(Kind::classify("a.FLAC", false), Kind::Audio);
        assert_eq!(Kind::classify("01.Mp4", false), Kind::Video);
        assert_eq!(Kind::classify("run.bat", false), Kind::Other);
    }
    #[test]
    fn validate_immutable_metadata() {
        let original = Catalog::demo();
        let mut changed = original.clone();
        let key = changed.items[3].id.clone();
        changed
            .regroup(std::slice::from_ref(&key), "待交材料")
            .unwrap();
        changed.items.reverse();
        let diff = changed.changed_groups(&original).unwrap();
        assert_eq!(diff.len(), 1);
        assert_eq!(diff[0].id, key);
        changed.items[0].modified_unix = Some(20);
        assert!(changed.changed_groups(&original).is_err());
        changed.items.pop();
        assert!(changed.changed_groups(&original).is_err());
    }
    #[test]
    fn invalid_batch_changes_nothing() {
        let mut c = Catalog::demo();
        let base = c.clone();
        let id = c.items[0].id.clone();
        for ids in [
            vec![],
            vec![id.clone(), "invalid".to_string()],
            vec![id.clone(), id.clone()],
        ] {
            assert!(c.regroup(&ids, "待核对").is_err());
        }
        for group in ["", "../目标", "目录:项目", "a\nb", "demo ", "\u{202e}txt"] {
            assert!(c.regroup(std::slice::from_ref(&id), group).is_err());
        }
        assert!(c.changed_groups(&base).unwrap().is_empty());
    }
    #[test]
    fn reject_unknown_fields_and_duplicates() {
        let mut v = serde_json::json!(Catalog::demo());
        v["command"] = serde_json::json!("never execute");
        assert!(Catalog::read(v.to_string().as_bytes()).is_err());
        let mut c = Catalog::demo();
        c.items.push(c.items[0].clone());
        assert!(c.validate().is_err());
        let mut c = Catalog::demo();
        c.items[0].name = "../wrong".to_string();
        assert!(c.validate().is_err());
        let mut c = Catalog::demo();
        c.sources.pop();
        assert!(c.validate().is_err());
    }
    #[test]
    fn unicode_and_bom() {
        let mut c = Catalog::new(DEFAULT_SOURCES.to_vec(), true);
        c.items.push(Entry::new(
            Source::Desktop,
            "我的相片 (2) 📸.jpg".to_string(),
            false,
            Some(1),
            None,
        ));
        let mut bytes = vec![239, 187, 191];
        bytes.extend(serde_json::to_vec(&c).unwrap());
        let loaded = Catalog::read(bytes.as_slice()).unwrap();
        assert_eq!(loaded.items[0].name, c.items[0].name);
        assert!(loaded.changed_groups(&c).unwrap().is_empty());
    }
    #[test]
    fn age_is_not_last_used() {
        let mut item = Entry::new(Source::Desktop, "日期.txt".into(), false, None, Some(3600));
        assert!(!item.is_recent(3600 + 7 * 86400, 7));
        assert!(item.is_recent(3600 + 7 * 86400 - 1, 7));
        item.modified_unix = None;
        assert!(!item.is_recent(0, 7));
    }
}
