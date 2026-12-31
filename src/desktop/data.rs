use super::{DResult, local, read_json, write_json};
use griddesk_preview::{Kind, Source, scan};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{System::Com::CoTaskMemFree, UI::Shell::*},
    core::GUID,
};
pub const BAR: &str = "@controls";
const SEEDS: [&str; 2] = ["日常", "娱乐"];
pub const SCENE_LIMIT: usize = 50;
pub const NAME_LIMIT: usize = 18;
static EMPTY_SCENE: std::sync::LazyLock<Scene> = std::sync::LazyLock::new(Scene::default);
pub const APP_GROUPS: [&str; 15] = [
    "常用入口",
    "日常办公",
    "文献与写作",
    "AI 助手",
    "社交通讯",
    "浏览器",
    "数据与编程",
    "地理与制图",
    "影音娱乐",
    "系统工具",
    "游戏平台",
    "游戏插件",
    "游戏",
    "其他应用",
    "待分类",
];
pub const FILE_GROUPS: [&str; 9] = [
    "文件夹",
    "文档",
    "图片",
    "安装包",
    "压缩包",
    "视频",
    "音频",
    "其他文件",
    "快捷方式",
];
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
pub struct Pin {
    pub secondary: bool,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub locked: bool,
}
impl Pin {
    pub fn valid(self) -> bool {
        (0.0..=1.).contains(&self.x) && (0.0..=1.).contains(&self.y)
    }
}
#[derive(Debug, Clone, Deserialize)]
pub struct App {
    pub id: String,
    pub title: String,
    pub path: String,
    pub category: String,
    pub sub: String,
    pub pending: bool,
}
#[derive(Deserialize, Default)]
pub struct Scene {
    pub name: String,
    pub shown: Vec<String>,
    pub files: bool,
    pub exceptions: Vec<String>,
    pub locations: Option<BTreeMap<String, Pin>>,
}
#[derive(Deserialize, Default)]
pub struct Library {
    pub version: u32,
    pub apps: Vec<App>,
    pub scenes: Vec<Scene>,
    pub downloads: bool,
    #[serde(skip)]
    pub menu_roots: Vec<PathBuf>,
    #[serde(skip)]
    pub steam: super::steam::Catalog,
    #[serde(skip)]
    pub portable: Vec<super::portable::Report>,
}
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Choices {
    pub key: u64,
    pub name: String,
    pub seed: Option<usize>,
    pub visibility: BTreeMap<String, bool>,
    pub pins: BTreeMap<String, Pin>,
    pub hidden: BTreeSet<String>,
    pub file_rules: BTreeMap<String, BTreeSet<String>>,
    pub file_choices: BTreeMap<String, bool>,
    pub file_groups: BTreeMap<String, String>,
    pub hidden_files: BTreeSet<String>,
    pub automatic_files: Option<bool>,
    pub custom_layout: bool,
    pub resets: BTreeSet<String>,
    pub rows: BTreeMap<String, u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub picker_open: BTreeMap<String, bool>,
    pub icon_order: BTreeMap<String, Vec<String>>,
    pub section_order: BTreeMap<String, Vec<String>>,
    pub display: DisplayPrefs,
    pub named: BTreeMap<String, BTreeSet<String>>,
    pub subgroups: BTreeMap<String, BTreeMap<String, String>>,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub scene: usize,
    pub views: Vec<Choices>,
    pub weather: super::weather::Config,
    pub next_key: u64,
    pub login_scene: Option<u64>,
    pub categories: BTreeMap<String, String>,
    pub reviewed: BTreeSet<String>,
    pub manual: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub portable_roots: BTreeSet<String>,
    pub custom: BTreeSet<String>,
    pub downloads: Option<bool>,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            scene: 0,
            views: SEEDS
                .iter()
                .enumerate()
                .map(|(i, t)| Choices {
                    key: i as u64 + 1,
                    name: t.to_string(),
                    seed: Some(i),
                    ..Choices::default()
                })
                .collect(),
            next_key: 3,
            login_scene: None,
            weather: Default::default(),
            categories: Default::default(),
            reviewed: Default::default(),
            manual: Default::default(),
            portable_roots: Default::default(),
            custom: Default::default(),
            downloads: None,
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct DisplayPrefs {
    pub mode: u8,
    pub single: bool,
    pub hide_bar: bool,
    pub dock: u8,
    pub groups: BTreeMap<String, u8>,
    pub widths: BTreeMap<String, u8>,
    pub icons: BTreeMap<String, String>,
    pub widgets: BTreeMap<String, (usize, i32, i32)>,
}
impl Choices {
    pub fn grouped(&self, name: &str, default: bool) -> bool {
        match self.display.groups.get(name) {
            Some(1) => true,
            Some(2 | 3) => false,
            _ => default,
        }
    }
    pub fn arrange(&self, g: &mut Group) {
        if g.files || g.control() {
            return;
        }
        if let Some(subs) = self.subgroups.get(&g.name) {
            for item in &mut g.items {
                if let Some(sub) = subs.get(&item.id) {
                    item.sub.clone_from(sub);
                }
            }
        }
        if let Some(order) = self.icon_order.get(&g.name) {
            let ranks: BTreeMap<_, _> = order.iter().enumerate().map(|(i, id)| (id, i)).collect();
            g.items
                .sort_by_key(|item| ranks.get(&item.id).copied().unwrap_or(usize::MAX));
        }
    }
    pub fn origin<'a>(&self, lib: &'a Library) -> &'a Scene {
        self.seed
            .and_then(|n| lib.scenes.get(n))
            .unwrap_or(&EMPTY_SCENE)
    }
}
impl Prefs {
    pub fn read() -> DResult<Self> {
        let file = local()?.join("choices.json");
        if !file.exists() {
            return Ok(Self::default());
        }
        let v: Self = read_json(&file)?;
        v.normalized()
    }
    pub(super) fn normalized(mut self) -> DResult<Self> {
        if self.views.is_empty() || self.views.len() > SCENE_LIMIT {
            return Err("场景数量无效，配置未更改".into());
        }
        // alpha.3/4 identified the two imported views by their positions.
        if self.views.len() == 2 && self.views.iter().all(|v| v.key == 0 && v.name.is_empty()) {
            for (i, v) in self.views.iter_mut().enumerate() {
                v.key = i as u64 + 1;
                v.name = SEEDS[i].into();
                v.seed = Some(i);
            }
        }
        self.scene = self.scene.min(self.views.len() - 1);
        let mut keys = BTreeSet::new();
        let mut names = BTreeSet::new();
        for scene in &mut self.views {
            if scene.key == 0
                || !keys.insert(scene.key)
                || !names.insert(scene.name.to_lowercase())
                || scene.seed.is_some_and(|n| n >= SEEDS.len())
                || scene.name.trim().is_empty()
                || scene.name.chars().count() > NAME_LIMIT
                || scene.name.chars().any(char::is_control)
            {
                return Err("场景标识或名称无效，配置未更改".into());
            }
            self.next_key = self
                .next_key
                .max(scene.key.checked_add(1).ok_or("场景编号无效")?);
            scene.pins.retain(|_, p| p.valid());
            scene.rows.retain(|_, n| (1..=8).contains(n));
        }
        Ok(self)
    }
    fn validate_name(&self, raw: &str, ignore: Option<usize>) -> DResult<String> {
        let t = raw.trim();
        if t.is_empty() || t.chars().count() > NAME_LIMIT || t.chars().any(char::is_control) {
            return Err("请输入 1 到 18 个字的场景名称。".into());
        }
        if self
            .views
            .iter()
            .enumerate()
            .any(|(i, v)| Some(i) != ignore && v.name.to_lowercase() == t.to_lowercase())
        {
            return Err("已存在同名场景，请换个名字。".into());
        }
        Ok(t.into())
    }
    pub fn rename(&mut self, name: &str) -> DResult<()> {
        self.view_mut().name = self.validate_name(name, Some(self.scene))?;
        Ok(())
    }
    pub fn create(&mut self, name: &str, copy: bool) -> DResult<()> {
        if self.views.len() >= SCENE_LIMIT {
            return Err("最多保留 50 个场景。".into());
        }
        let name = self.validate_name(name, None)?;
        let mut view = if copy {
            self.view().clone()
        } else {
            Choices::default()
        };
        view.key = self.next_key;
        view.name = name;
        self.next_key = self.next_key.checked_add(1).ok_or("场景编号无效")?;
        self.views.push(view);
        self.scene = self.views.len() - 1;
        Ok(())
    }
    pub fn remove_current(&mut self) -> DResult<()> {
        if self.views.len() <= 1 {
            return Err("至少保留一个场景。".into());
        }
        if self.login_scene == Some(self.view().key) {
            self.login_scene = None;
        }
        self.views.remove(self.scene);
        self.scene = self.scene.min(self.views.len() - 1);
        Ok(())
    }
    pub fn save(&self) -> DResult<()> {
        write_json(&local()?.join("choices.json"), self)
    }
    pub fn view(&self) -> &Choices {
        &self.views[self.scene]
    }
    pub fn view_mut(&mut self) -> &mut Choices {
        &mut self.views[self.scene]
    }
    pub fn position(&self, lib: &Library, k: &str, dual: bool) -> Option<Pin> {
        let key = slot(k, dual);
        if let Some(pin) = self.view().pins.get(&key) {
            return Some(*pin);
        }
        if self.view().custom_layout || !dual {
            return None;
        }
        self.view()
            .origin(lib)
            .locations
            .as_ref()?
            .get(k)
            .copied()
            .filter(|p| p.valid())
    }
    pub fn choose(&mut self, id: &str, on: bool) {
        self.reviewed.insert(id.to_string());
        self.view_mut().visibility.insert(id.to_string(), on);
    }
}
pub fn slot(k: &str, dual: bool) -> String {
    format!("{}:{k}", if dual { "dual" } else { "single" })
}
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub path: String,
    pub sub: String,
    pub kind: Option<Kind>,
    pub source: Option<Source>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub files: bool,
    pub items: Vec<Item>,
}
impl Group {
    pub fn control(&self) -> bool {
        self.name == BAR
    }
}
pub fn known(id: &GUID) -> Option<PathBuf> {
    let x = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()? };
    let path = unsafe {
        let value = x.to_string();
        CoTaskMemFree(Some(x.as_ptr().cast()));
        value.ok()?
    };
    let p = PathBuf::from(path);
    if p.is_absolute() && !p.to_string_lossy().starts_with("\\\\") {
        Some(p)
    } else {
        None
    }
}
pub fn shell_app(path: &str) -> bool {
    path.strip_prefix("shell:AppsFolder\\")
        .is_some_and(|s| s.contains('!') && !s.contains(['\\', '/', ':', '"', '\0']))
}
pub fn launchable(path: &str) -> bool {
    if shell_app(path) || super::steam::uri_id(path).is_some() {
        return true;
    }
    let p = Path::new(path);
    !path.starts_with("\\\\")
        && p.is_absolute()
        && matches!(
            griddesk_preview::ext(path).as_str(),
            "lnk" | "url" | "appref-ms" | "exe"
        )
        && p.is_file()
}
fn shortcuts(start: &Path, recurse: bool, files: &mut Vec<PathBuf>) {
    if files.len() > 4000 {
        return;
    }
    let Ok(items) = fs::read_dir(start) else {
        return;
    };
    for e in items.flatten() {
        use std::os::windows::fs::MetadataExt;
        let Ok(meta) = e.metadata() else { continue };
        if meta.file_attributes() & (2 | 4 | 1024 | 4096) != 0 {
            continue;
        }
        if meta.is_dir() && recurse {
            shortcuts(&e.path(), true, files)
        } else if meta.is_file()
            && matches!(
                griddesk_preview::ext(&e.file_name().to_string_lossy()).as_str(),
                "lnk" | "url" | "appref-ms"
            )
        {
            files.push(e.path());
        }
    }
}
pub(super) fn noise(n: &str) -> bool {
    let n = n.to_lowercase();
    [
        "uninstall",
        "readme",
        "卸载",
        "使用说明",
        "griddesk",
        "桌面卡片",
        "pecofence",
        "lumadock",
        "启动文件夹",
        "license",
        "帮助",
        "更新日志",
        "安装程序",
        "startup",
        "客户反馈",
        "unins",
        "redistributable",
        "runtime",
        "crashpad",
        "updater",
        "uninstaller",
        "troubleshoot",
        "repair",
        "elevate",
        "update service",
        "使用手册",
        "安全模式",
        "反馈中心",
    ]
    .iter()
    .any(|t| n.contains(t))
}
pub(super) fn guess(n: &str) -> &'static str {
    let t = n.to_lowercase();
    for (k, words) in [
        (
            "日常办公",
            "word|excel|powerpoint|wps|outlook|visio|notion|腾讯文档|office",
        ),
        (
            "AI 助手",
            "chatgpt|deepseek|codex|claude|豆包|千问|zcode|cockpit|cc switch|lm studio|workbuddy|antigravity|gemini|cursor|z code|open webui",
        ),
        (
            "社交通讯",
            "微信|腾讯会议|weixin|wechat|teams|飞书|telegram|kook|黑盒语音",
        ),
        (
            "影音娱乐",
            "哔哩|网易云音乐|音乐|youtube|potplayer|spotify|抖音|bilibili",
        ),
        ("游戏平台", "steam.exe|epic games|wegame|battle.net|xbox"),
        ("游戏插件", "vortex|steam++|加速器|watt toolkit"),
        (
            "系统工具",
            "afterburner|rivatuner|nvidia|everything|flclash|控制面板",
        ),
        (
            "数据与编程",
            "visual studio|python|git bash|github desktop|powershell|pycharm|rstudio|matlab|stata|vscode|终端",
        ),
        ("地理与制图", "arcgis|qgis|google earth"),
        ("浏览器", "chrome|firefox|浏览器|edge"),
        ("文献与写作", "zotero|endnote"),
    ] {
        if words.split('|').any(|w| t.contains(w)) {
            return k;
        }
    }
    match t.as_str() {
        "steam" => "游戏平台",
        "qq" => "社交通讯",
        _ => "待分类",
    }
}
impl Library {
    pub fn load() -> DResult<Self> {
        Self::load_with(&Prefs::read()?)
    }
    pub fn load_with(p: &Prefs) -> DResult<Self> {
        let file = local()?.join("import-117.json");
        let mut lib: Self = if file.exists() {
            read_json(&file)?
        } else {
            Self {
                version: 1,
                downloads: true,
                scenes: SEEDS
                    .iter()
                    .enumerate()
                    .map(|(i, name)| Scene {
                        name: name.to_string(),
                        files: i == 0,
                        ..Scene::default()
                    })
                    .collect(),
                ..Default::default()
            }
        };
        if lib.version != 1
            || lib.scenes.len() != SEEDS.len()
            || lib.scenes.iter().zip(SEEDS).any(|(s, t)| s.name != t)
        {
            return Err("无法识别本机导入的场景，保留现有桌面".into());
        }
        lib.menu_roots = [FOLDERID_Programs, FOLDERID_CommonPrograms]
            .iter()
            .filter_map(known)
            .collect();
        lib.apps.retain(|e| launchable(&e.path));
        let mut paths: Vec<PathBuf> = vec![];
        for f in [FOLDERID_Desktop, FOLDERID_PublicDesktop]
            .iter()
            .filter_map(known)
        {
            shortcuts(&f, false, &mut paths)
        }

        for f in &lib.menu_roots {
            shortcuts(f, true, &mut paths);
        }
        let mut seen = lib
            .apps
            .iter()
            .map(|e| e.path.to_lowercase())
            .collect::<BTreeSet<_>>();
        let mut labels = lib
            .apps
            .iter()
            .map(|e| e.title.to_lowercase())
            .collect::<BTreeSet<_>>();
        for path in paths {
            let title = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let raw = path.to_string_lossy().to_string();
            if noise(&title)
                || !seen.insert(raw.to_lowercase())
                || !labels.insert(title.to_lowercase())
            {
                continue;
            }
            let id = format!("shortcut:{}", raw.to_lowercase());
            let category = guess(&title).to_string();
            lib.apps.push(App {
                id,
                title,
                path: raw,
                category,
                sub: String::new(),
                pending: true,
            });
        }
        super::discover::installed(&mut lib, &mut seen, &mut labels);
        super::discover::manual(&mut lib, &p.manual);
        super::steam::scan(&mut lib);
        super::portable::scan(&mut lib, &p.portable_roots);
        for a in &mut lib.apps {
            if a.sub.is_empty() {
                a.sub = super::discover::suggest_sub(&a.category, &a.title).into();
            }
        }
        Ok(lib)
    }
    pub fn category<'a>(&self, p: &'a Prefs, a: &'a App) -> &'a str {
        p.categories
            .get(&a.id)
            .map_or(a.category.as_str(), String::as_str)
    }
    pub fn show(&self, p: &Prefs, a: &App) -> bool {
        self.show_in(p.view(), a)
    }
    pub fn show_in(&self, view: &Choices, a: &App) -> bool {
        view.visibility
            .get(&a.id)
            .copied()
            .unwrap_or_else(|| view.origin(self).shown.contains(&a.id))
    }
    pub fn pending(&self, p: &Prefs) -> usize {
        self.apps
            .iter()
            .filter(|a| a.pending && !p.reviewed.contains(&a.id))
            .count()
    }
    pub fn collect(&self, p: &Prefs) -> DResult<Vec<Group>> {
        let scene = p.view().origin(self);
        let mut groups: Vec<Group> = vec![Group {
            name: BAR.into(),
            items: vec![],
            files: false,
        }];
        let mut push = |k: &str, item: Item, files: bool| {
            if p.view().hidden.contains(k) {
                return;
            }
            if let Some(g) = groups.iter_mut().find(|g| g.name == k && g.files == files) {
                g.items.push(item)
            } else {
                groups.push(Group {
                    name: k.to_string(),
                    items: vec![item],
                    files,
                });
            }
        };
        let mut apps = self
            .apps
            .iter()
            .filter(|a| self.show(p, a))
            .collect::<Vec<_>>();
        apps.sort_by_key(|a| {
            scene
                .shown
                .iter()
                .position(|id| *id == a.id)
                .unwrap_or(usize::MAX)
        });
        for a in apps {
            let k = self.category(p, a);
            let sub = if k == a.category {
                a.sub.clone()
            } else {
                String::new()
            };
            push(
                k,
                Item {
                    id: a.id.clone(),
                    title: a.title.clone(),
                    path: a.path.clone(),
                    sub,
                    source: None,
                    kind: None,
                },
                false,
            );
        }
        for item in file_list(p.downloads.unwrap_or(self.downloads))? {
            if file_visible(p.view(), scene, &item) {
                let title = file_group(p.view(), &item);
                push(&title, item, true);
            }
        }
        for group in &mut groups {
            p.view().arrange(group);
        }
        let mut expanded = Vec::new();
        for g in groups {
            if g.control() && p.view().display.hide_bar {
                continue;
            }
            if p.view().display.groups.get(&g.name) == Some(&3) && !g.files && !g.control() {
                let parts = super::layout::sections(&g, p.view());
                if !parts.is_empty() {
                    for (title, ids) in parts {
                        let name = if title.is_empty() {
                            g.name.clone()
                        } else {
                            format!("{} · {title}", g.name)
                        };
                        if !p.view().hidden.contains(&name) {
                            expanded.push(Group {
                                name,
                                files: false,
                                items: ids.into_iter().map(|i| g.items[i].clone()).collect(),
                            });
                        }
                    }
                    continue;
                }
            }
            expanded.push(g);
        }
        let mut groups = expanded;
        groups.sort_by_key(|g| {
            if g.control() {
                0
            } else if g.files {
                100 + FILE_GROUPS.iter().position(|&x| x == g.name).unwrap_or(20)
            } else {
                1 + APP_GROUPS.iter().position(|&x| x == g.name).unwrap_or(30)
            }
        });
        Ok(groups)
    }
}
pub fn file_group(v: &Choices, e: &Item) -> String {
    v.file_groups
        .get(&e.id)
        .cloned()
        .unwrap_or_else(|| e.kind.unwrap().label().to_string())
}
pub fn file_visible(v: &Choices, scene: &Scene, e: &Item) -> bool {
    let legacy = e.id.split('#').next().unwrap_or_default();
    if v.hidden_files.contains(&e.id) {
        return false;
    }
    if let Some(&on) = v.file_choices.get(&e.id) {
        return on;
    }
    if v.hidden_files.contains(legacy) {
        return false;
    }
    if let Some(set) = v.file_rules.get(e.source.unwrap().key()) {
        return set.contains(e.kind.unwrap().key());
    }
    v.automatic_files.unwrap_or(scene.files) ^ scene.exceptions.contains(&e.path)
}
pub fn file_list(downloads: bool) -> DResult<Vec<Item>> {
    let mut sources = vec![Source::Desktop];
    if downloads {
        sources.push(Source::Downloads);
    }
    let roots = sources
        .iter()
        .map(|s| Ok((*s, scan::known(*s)?)))
        .collect::<DResult<BTreeMap<_, _>>>()?;
    let cat = scan::roots(&sources)?;
    let mut out = Vec::new();
    for e in cat.items {
        if e.kind == Kind::Shortcut && e.source == Source::Desktop {
            continue;
        }
        let path = roots[&e.source].join(&e.name).to_string_lossy().to_string();
        let mut item = Item {
            id: e.id,
            title: e.name,
            path,
            sub: String::new(),
            kind: Some(e.kind),
            source: Some(e.source),
        };
        item.id = super::actions::stamped_id(&item);
        out.push(item);
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_direct_shell_command() {
        assert!(!launchable("https://example.org"));
        assert!(!launchable("cmd /c echo 1"));
        assert!(!launchable("\\\\server\\file.exe"));
        assert!(!shell_app("shell:AppsFolder\\bad!\\file"));
        assert!(shell_app("shell:AppsFolder\\Example_1!App"));
    }
    #[test]
    fn upgrade_two_views_and_edit_independently() {
        let raw = r#"{"scene":1,"views":[{"hidden":["文档"]},{"visibility":{"sample":true},"automatic_files":false}]}"#;
        let mut p = serde_json::from_str::<Prefs>(raw)
            .unwrap()
            .normalized()
            .unwrap();
        assert_eq!(p.view().name, "娱乐");
        assert!(p.create(" 日常 ", false).is_err());
        p.create("周末", true).unwrap();
        p.choose("sample", false);
        p.view_mut().automatic_files = Some(true);
        assert!(p.views[1].visibility["sample"]);
        assert_eq!(p.views[1].automatic_files, Some(false));
        p.scene = 0;
        assert!(p.view().hidden.contains("文档"));
        p.remove_current().unwrap();
        assert_eq!(p.view().seed, Some(1));
        p.rename("游戏时光").unwrap();
        assert_eq!(p.view().seed, Some(1));
        p.create("临时", false).unwrap();
        assert!(p.view().visibility.is_empty());
        assert_eq!(p.view().seed, None);
        assert_eq!(
            p,
            serde_json::from_str::<Prefs>(&serde_json::to_string(&p).unwrap())
                .unwrap()
                .normalized()
                .unwrap()
        );
        p.remove_current().unwrap();
        p.remove_current().unwrap();
        assert!(p.remove_current().is_err());
    }
    #[test]
    fn new_scenes_do_not_depend_on_an_import_index() {
        let mut p = Prefs::default();
        let mut lib = Library::default();
        lib.scenes.push(Scene {
            files: true,
            shown: vec!["app".into()],
            ..Default::default()
        });
        let app = App {
            id: "app".into(),
            title: "A".into(),
            path: "".into(),
            category: "".into(),
            sub: "".into(),
            pending: false,
        };
        p.create("复制", true).unwrap();
        assert!(lib.show(&p, &app));
        assert!(p.view().origin(&lib).files);
        p.create("空白", false).unwrap();
        assert!(!lib.show(&p, &app));
        assert!(!p.view().origin(&lib).files);
    }
    #[test]
    fn separate_scenes_and_pins() {
        let mut p = Prefs::default();
        p.choose("item", true);
        p.view_mut().pins.insert(slot("a", true), Pin::default());
        p.scene = 1;
        assert!(p.view().pins.is_empty() && p.view().visibility.is_empty());
        p.scene = 0;
        assert!(p.view().visibility["item"]);
        assert!(!p.view().pins.contains_key(&slot("a", false)));
    }
}

#[cfg(test)]
mod file_rules_tests {
    use super::*;
    #[test]
    fn rules_are_independent_and_new_items_do_not_inherit_exceptions() {
        let mut v = Choices::default();
        let daily = Scene {
            files: true,
            ..Default::default()
        };
        let mut e = Item {
            id: "same#1".into(),
            path: "x".into(),
            title: "x".into(),
            kind: Some(Kind::Document),
            source: Some(Source::Downloads),
            sub: String::new(),
        };
        v.file_rules
            .insert("downloads".into(), BTreeSet::from(["folder".into()]));
        assert!(!file_visible(&v, &daily, &e));
        e.source = Some(Source::Desktop);
        assert!(file_visible(&v, &daily, &e));
        e.source = Some(Source::Downloads);
        v.file_choices.insert(e.id.clone(), true);
        assert!(file_visible(&v, &daily, &e));
        v.file_groups.insert(e.id.clone(), "研究".into());
        assert_eq!(file_group(&v, &e), "研究");
        e.id = "same#2".into();
        assert!(!file_visible(&v, &daily, &e));
        assert_eq!(file_group(&v, &e), "文档");
        assert!(!file_visible(&Choices::default(), &Scene::default(), &e));
    }
}
