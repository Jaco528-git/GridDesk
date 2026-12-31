//! The app picker edits only scene choices and classification deltas. It
//! merges those changes with fresh layout data from the desktop process.
#[path = "files.rs"]
mod files;
#[path = "panel.rs"]
mod panel;
#[path = "picker.rs"]
mod picker;
#[path = "preferences.rs"]
mod preferences;
#[path = "sources.rs"]
mod sources;
pub use files::FileCmd;
#[path = "editor.rs"]
mod editor;
pub use editor::Tool;
#[path = "settings.rs"]
mod settings;
use super::startup;
use super::{DResult, actions, data::*, paint::Cache, session};
use crate::{
    graphics::Painter,
    layout::{Action, Rect, State, r},
    view::Hits,
};
pub use panel::Op;
pub use settings::{RAIL, rail};
use std::{cell::RefCell, rc::Rc};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Open,
    Tool(Tool),
    Pick(usize),
    Create,
    Cancel,
    PickPage(bool),
    Appearance,
    System,
    Layout,
    Preview,
    Export,
    Import,
    Pause,
    Files,
    Portable,
    AddRoot,
    RemoveRoot,
    RescanRoots,
    RootStep(bool),
    ResultStep(bool),
    Review(usize),
    Browser,
    Search,
    ClearSearch,
    AutoStart,
    Downloads,
    File(FileCmd),
    Panel(Op),
    Filter(usize),
    Fold(usize),
    GroupCheck(usize),
    Expand(bool),
    Scroll,
    Toggle(usize),
    Dismiss(usize),
    Category(usize),
    Choice(usize),
    Query,
    Clear,
    Smart,
    All(bool),
    Restore,
    Apply,
}
#[derive(Clone)]
pub struct Manager {
    lib: Rc<Library>,
    base: Prefs,
    p: Prefs,
    panel: panel::Panel,
    extra: Option<Cmd>,
    login: startup::State,
    base_style: crate::layout::Style,
    live: bool,
    nav_edit: bool,
    nav_query: String,
    card: String,
    preview: Option<preferences::Plan>,
    restoring: Option<(Prefs, crate::layout::Style, Prefs)>,
    files: files::List,
    root_index: usize,
    candidate_offset: usize,
    scan_time: std::time::Instant,
    scope: usize,
    offset: usize,
    filtered_open: std::collections::BTreeMap<String, bool>,
    query: String,
    edit: bool,
    replace: Option<usize>,
    popup: Option<editor::Popup>,
    cache: Rc<RefCell<Cache>>,
}
impl std::fmt::Debug for Manager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GridDesk display choices")
    }
}
impl Manager {
    pub fn new(pending: bool) -> DResult<Self> {
        let p = Prefs::read()?;
        let lib = Library::load_with(&p)?;
        let scope = if pending && lib.pending(&p) > 0 { 2 } else { 0 };
        Ok(Self {
            lib: Rc::new(lib),
            base: p.clone(),
            p,
            scope,
            panel: Default::default(),
            extra: None,
            login: startup::status(),
            base_style: crate::input::load(),
            live: super::active(),
            nav_edit: false,
            nav_query: String::new(),
            offset: 0,
            card: "AI 助手".into(),
            preview: None,
            restoring: None,
            files: Default::default(),
            root_index: 0,
            candidate_offset: 0,
            scan_time: std::time::Instant::now(),
            filtered_open: Default::default(),
            query: String::new(),
            edit: false,
            replace: None,
            popup: None,
            cache: Rc::new(RefCell::new(Cache::new()?)),
        })
    }
    pub fn panel_example() -> DResult<Self> {
        let lib = Library {
            scenes: vec![
                Scene {
                    files: true,
                    ..Default::default()
                },
                Scene::default(),
            ],
            ..Default::default()
        };
        let mut m = Self {
            lib: Rc::new(lib),
            base: Prefs::default(),
            p: Prefs::default(),
            panel: panel::Panel::default(),
            extra: None,
            login: startup::status(),
            base_style: crate::input::load(),
            live: super::active(),
            nav_edit: false,
            nav_query: String::new(),
            scope: 0,
            offset: 0,
            card: "AI 助手".into(),
            preview: None,
            restoring: None,
            files: Default::default(),
            root_index: 0,
            candidate_offset: 0,
            scan_time: std::time::Instant::now(),
            filtered_open: Default::default(),
            query: String::new(),
            edit: false,
            replace: None,
            popup: None,
            cache: Rc::new(RefCell::new(Cache::new()?)),
        };
        m.p.create("专注", false)?;
        m.p.scene = 0;
        m.scenes();
        Ok(m)
    }
    pub fn picker_example() -> DResult<Self> {
        let mut m = Self::panel_example()?;
        m.panel = Default::default();
        for (cat, sub, titles) in [
            ("常用入口", "", &["个人管理", "知识库"][..]),
            (
                "日常办公",
                "Office",
                &[
                    "Excel",
                    "Outlook",
                    "PowerPoint",
                    "Visio",
                    "Word",
                    "WPS Office",
                ],
            ),
            ("日常办公", "文档与协作", &["Notion", "腾讯文档", "飞书"]),
            ("AI 助手", "对话助手", &["ChatGPT", "Claude", "豆包"]),
            ("AI 助手", "Agent 平台", &["WorkBuddy", "Z Code", "Codex"]),
            ("AI 助手", "插件与配套工具", &["Cockpit Tools", "CC Switch"]),
            ("社交通讯", "", &["微信", "QQ", "腾讯会议"]),
            ("影音娱乐", "", &["网易云音乐", "哔哩哔哩"]),
            ("游戏平台", "", &["Steam", "Epic Games"]),
            ("游戏插件", "", &["Vortex", "Steam++"]),
            ("系统工具", "", &["Everything", "任务管理器"]),
        ] {
            for title in titles {
                let lib = Rc::get_mut(&mut m.lib).unwrap();
                lib.apps.push(App {
                    id: title.to_string(),
                    title: title.to_string(),
                    category: cat.into(),
                    sub: sub.into(),
                    path: String::new(),
                    pending: false,
                });
                if matches!(
                    *title,
                    "个人管理"
                        | "Excel"
                        | "Word"
                        | "PowerPoint"
                        | "Notion"
                        | "腾讯文档"
                        | "ChatGPT"
                        | "Claude"
                        | "微信"
                        | "QQ"
                        | "Steam"
                ) {
                    m.p.choose(title, true);
                }
            }
        }
        m.p.view_mut().picker_open.insert("日常办公".into(), true);
        m.p.view_mut()
            .picker_open
            .insert("日常办公/Office".into(), false);
        m.base = m.p.clone();
        Ok(m)
    }
    pub fn focus_card(&mut self, k: String) {
        self.card = k;
        self.extra = Some(Cmd::Layout);
    }
    pub fn focus_member(&mut self, id: &str) -> DResult<()> {
        let i = self
            .lib
            .apps
            .iter()
            .position(|a| a.id == id)
            .ok_or("应用已变化，请重新选择")?;
        self.query = self.lib.apps[i].title.clone();
        self.tool(Tool::Sub(i))
    }
    pub fn sample_moved(&self) -> bool {
        self.p
            .view()
            .subgroups
            .get("AI 助手")
            .and_then(|m| m.get("ChatGPT"))
            .is_some_and(|s| s == "Agent 平台")
            && self.p.view().visibility.get("ChatGPT") == self.base.view().visibility.get("ChatGPT")
    }
    pub fn demo_files(&mut self) {
        self.panel = Default::default();
        self.extra = Some(Cmd::Files);
        self.p.downloads = Some(true);
        self.files.items = griddesk_preview::Catalog::demo()
            .items
            .into_iter()
            .map(|e| Item {
                id: e.id,
                title: e.name,
                path: String::new(),
                sub: String::new(),
                source: Some(e.source),
                kind: Some(e.kind),
            })
            .collect();
    }
    pub fn searching(&self) -> bool {
        self.nav_edit
    }
    pub fn blur_search(&mut self) {
        self.nav_edit = false;
    }
    pub fn refresh(&mut self) -> bool {
        if self.scan_time.elapsed().as_secs() >= 72
            && self.popup.is_none()
            && self.preview.is_none()
            && self.replace.is_none()
        {
            self.scan_time = std::time::Instant::now();
            if let Ok(lib) = Library::load_with(&self.p) {
                self.lib = Rc::new(lib);
                return true;
            }
        }
        let next = (super::active(), startup::status());
        if next == (self.live, self.login) {
            return false;
        }
        (self.live, self.login) = next;
        true
    }
    pub fn scenes(&mut self) {
        self.extra = None;
        self.panel.open(&self.p);
        self.replace = None;
        self.edit = false;
    }
    pub fn key(&mut self, c: char) {
        if self.popup.is_some() {
            self.type_popup(c);
            return;
        }
        if self.nav_edit {
            if c == '\u{8}' {
                self.nav_query.pop();
            } else if !c.is_control() && self.nav_query.chars().count() < 36 {
                self.nav_query.push(c);
            }
            return;
        }
        if self.extra == Some(Cmd::Files) && self.files.edit {
            self.files.key(c);
            return;
        }
        if self.panel.visible {
            self.panel.key(c, &mut self.p);
            return;
        }
        if !self.edit || self.replace.is_some() {
            return;
        }
        if c == '\u{8}' {
            self.query.pop();
        } else if !c.is_control() && self.query.chars().count() < 60 {
            self.query.push(c);
        }
        self.reset_filter();
    }
    pub fn editing(&self) -> bool {
        self.popup.is_some()
            || self.extra == Some(Cmd::Files) && self.files.edit
            || self.nav_edit
            || self.panel.typing()
            || self.edit
    }
    pub fn escape(&mut self) -> bool {
        if self.popup.take().is_some() {
            return true;
        }
        if self.preview.take().is_some() {
            self.restoring = None;
            return true;
        }
        if self.nav_edit || !self.nav_query.is_empty() {
            self.nav_edit = false;
            self.nav_query.clear();
            return true;
        }
        if self.extra == Some(Cmd::Files) && self.files.edit {
            self.files.edit = false;
            return true;
        }
        if self.extra.take().is_some() {
            return true;
        }
        if self.panel.visible {
            self.panel.escape();
            return true;
        }
        if self.replace.take().is_some() {
            return true;
        }
        if self.edit {
            self.edit = false;
            return true;
        }
        false
    }
    fn combine(&self, mut current: Prefs) -> DResult<Prefs> {
        let structure = |p: &Prefs| {
            p.views
                .iter()
                .map(|v| (v.key, v.name.clone(), v.seed))
                .collect::<Vec<_>>()
        };
        if structure(&current) != structure(&self.base) || current.next_key != self.base.next_key {
            return Err("其他窗口已修改场景列表。请重新打开管理窗口，避免覆盖新设置。".into());
        }
        let mut views = Vec::new();
        for draft in &self.p.views {
            let Some(n) = self.base.views.iter().position(|v| v.key == draft.key) else {
                views.push(draft.clone());
                continue;
            };
            let before = &self.base.views[n];
            // Dragging cards while this window is open must not lose their new locations.
            let mut v = current.views[n].clone();
            v.name = draft.name.clone();
            if before.file_rules != draft.file_rules {
                v.file_rules = draft.file_rules.clone();
            }
            if before.file_choices != draft.file_choices {
                v.file_choices = draft.file_choices.clone();
            }
            if before.file_groups != draft.file_groups {
                v.file_groups = draft.file_groups.clone();
            }
            for id in before.hidden_files.difference(&draft.hidden_files) {
                v.hidden_files.remove(id);
            }
            if before.display != draft.display {
                let sync = before.display.widgets == draft.display.widgets;
                let last = v.display.widgets.clone();
                v.display = draft.display.clone();
                if sync {
                    v.display.widgets = last;
                }
            }
            if before.resets != draft.resets {
                v.resets = draft.resets.clone();
            }
            if before.pins != draft.pins {
                v.pins = draft.pins.clone();
            }
            if before.named != draft.named {
                v.named = draft.named.clone();
            }
            for (cat, members) in &draft.subgroups {
                for (id, label) in members {
                    if before.subgroups.get(cat).and_then(|m| m.get(id)) != Some(label) {
                        let current = v.subgroups.entry(cat.clone()).or_default();
                        if current.get(id) != before.subgroups.get(cat).and_then(|m| m.get(id))
                            && current.get(id) != Some(label)
                        {
                            return Err("这个应用在桌面上刚换过小组，请重新打开设置再试。".into());
                        }
                        current.insert(id.clone(), label.clone());
                    }
                }
            }
            for (key, open) in &draft.picker_open {
                if before.picker_open.get(key) != Some(open) {
                    v.picker_open.insert(key.clone(), *open);
                }
            }
            for name in before.hidden.difference(&draft.hidden) {
                v.hidden.remove(name);
            }
            if before.automatic_files != draft.automatic_files {
                v.automatic_files = draft.automatic_files;
            }
            for (id, val) in &draft.visibility {
                if before.visibility.get(id) != Some(val) {
                    v.visibility.insert(id.clone(), *val);
                    if *val && let Some(a) = self.lib.apps.iter().find(|a| a.id == *id) {
                        v.hidden.remove(self.lib.category(&self.p, a));
                    }
                }
            }
            views.push(v);
        }
        if self.p.downloads != self.base.downloads {
            current.downloads = self.p.downloads;
        }
        current.views = views;
        if self.p.portable_roots != self.base.portable_roots {
            if current.portable_roots != self.base.portable_roots
                && current.portable_roots != self.p.portable_roots
            {
                return Err("扫描目录已在其他窗口修改，请重开设置。".into());
            }
            current.portable_roots.clone_from(&self.p.portable_roots);
        }
        current.manual.extend(self.p.manual.iter().cloned());
        current.custom.extend(self.p.custom.iter().cloned());
        for id in self.base.categories.keys() {
            if !self.p.categories.contains_key(id) {
                current.categories.remove(id);
            }
        }
        if self.p.scene != self.base.scene || self.p.views.len() != self.base.views.len() {
            current.scene = self.p.scene;
        } else if current.scene != self.base.scene {
            return Err("桌面场景已从其他窗口切换，请重开设置，避免覆盖。".into());
        }
        if self.p.login_scene != self.base.login_scene {
            current.login_scene = self.p.login_scene;
        }
        current.next_key = self.p.next_key;
        if self.p.weather != self.base.weather {
            if current.weather != self.base.weather && current.weather != self.p.weather {
                return Err("其他窗口已修改天气设置，请重新打开。".into());
            }
            current.weather = self.p.weather.clone();
        }
        if current.weather.online && !current.weather.enabled() {
            return Err("请先填写天气城市，或关闭联网天气。".into());
        }
        for (id, val) in &self.p.categories {
            if self.base.categories.get(id) != Some(val) {
                current.categories.insert(id.clone(), val.clone());
            }
        }
        current
            .reviewed
            .extend(self.p.reviewed.difference(&self.base.reviewed).cloned());
        Ok(current)
    }
    fn merge(&mut self, style: &crate::layout::Style) -> DResult<()> {
        if self.panel.edit.is_some() {
            self.panel.commit(&mut self.p)?;
        }
        self.p.weather.city = self.p.weather.city.trim().to_owned();
        let current = self.combine(Prefs::read()?)?;
        // Reject a layout that cannot fit before committing it.
        let screens = super::screens::read()?;
        super::layout::plan(
            &self.lib.collect(&current)?,
            &current,
            &self.lib,
            style,
            &screens,
        )?;
        let latest = crate::input::load();
        let style_changed = *style != self.base_style;
        if style_changed && latest != self.base_style && latest != *style {
            return Err("其他窗口已调整外观，请重新打开设置后再应用。".into());
        }
        crate::desktop::backup::save(&current, if style_changed { style } else { &latest })?;
        if style_changed {
            self.base_style = style.clone();
        }
        self.p = current.clone();
        self.base = current;
        self.offset = 0;
        super::apply()
    }
    fn set(&mut self, i: usize, on: bool) {
        if let Some(app) = self.lib.apps.get(i) {
            if on {
                let cat = self.lib.category(&self.p, app).to_owned();
                if self.p.view_mut().hidden.remove(&cat) {
                    // An explicit check in a hidden group should reveal only the requested items.
                    let previous = self
                        .lib
                        .apps
                        .iter()
                        .filter(|a| {
                            self.lib.category(&self.p, a) == cat && self.lib.show(&self.p, a)
                        })
                        .map(|a| a.id.clone())
                        .collect::<Vec<_>>();
                    for id in previous {
                        self.p.view_mut().visibility.insert(id, false);
                    }
                }
            }
            self.p.choose(&app.id, on);
        }
    }
    fn work(&mut self, cmd: Cmd, height: f32, style: &crate::layout::Style) -> DResult<()> {
        if self.panel.visible && matches!(cmd, Cmd::Search | Cmd::ClearSearch) {
            self.panel.applied();
        }
        self.edit = cmd == Cmd::Query;
        self.files.edit = false;
        match cmd {
            Cmd::Preview => self.preview = Some(self.preview_plan(style)?),
            Cmd::Search | Cmd::ClearSearch => {
                if cmd == Cmd::ClearSearch {
                    self.nav_query.clear();
                }
                self.nav_edit = true;
            }
            Cmd::AddRoot
            | Cmd::RemoveRoot
            | Cmd::RescanRoots
            | Cmd::RootStep(_)
            | Cmd::ResultStep(_)
            | Cmd::Review(_) => self.sources(cmd, height)?,
            Cmd::File(op) => self.file_action(op, height)?,
            Cmd::Downloads => {
                self.p.downloads = Some(!self.p.downloads.unwrap_or(self.lib.downloads));
                if self.extra == Some(Cmd::Files) {
                    self.load_files()?;
                }
            }
            Cmd::AutoStart => {
                self.login = startup::status();
                startup::set(self.login != startup::State::On)?;
                self.login = startup::status();
            }
            Cmd::Panel(op) => {
                self.panel.act(op, &mut self.p, &self.lib)?;
                self.reset_filter();
            }
            Cmd::Filter(i) => {
                self.scope = i;
                self.reset_filter();
            }
            Cmd::Fold(_) | Cmd::GroupCheck(_) | Cmd::Expand(_) => self.section_action(cmd, height),
            Cmd::Toggle(i) => self.set(i, !self.checked(i)),
            Cmd::Dismiss(i) => self.set(i, false),
            Cmd::Category(i) => self.tool(Tool::Main(i))?,
            Cmd::Tool(t) => self.tool(t)?,
            Cmd::Pick(i) => {
                let target = self.popup.as_ref().map(|x| x.tool);
                self.pick(Some(i))?;
                if let Some(Tool::Sub(n) | Tool::Main(n)) = target {
                    self.reveal_member(n, height);
                }
            }
            Cmd::Create => self.pick(None)?,
            Cmd::Cancel => {
                self.popup = None;
                self.preview = None;
                self.restoring = None;
            }
            Cmd::PickPage(next) => self.turn_popup(next),
            Cmd::Choice(n) => {
                if let Some(i) = self.replace.take()
                    && n < APP_GROUPS.len()
                {
                    let a = &self.lib.apps[i];
                    self.p.categories.insert(a.id.clone(), APP_GROUPS[n].into());
                }
            }
            Cmd::Clear => {
                self.query.clear();
                self.reset_filter();
                self.edit = true;
            }
            Cmd::Smart | Cmd::All(_) => {
                for i in self.tree().matches {
                    let a = &self.lib.apps[i];
                    if let Cmd::All(v) = cmd {
                        self.set(i, v)
                    } else if a.pending
                        && !self.base.reviewed.contains(&a.id)
                        && !matches!(
                            self.lib.category(&self.p, a),
                            "待分类" | "其他应用" | "辅助组件"
                        )
                    {
                        self.set(i, true)
                    }
                }
            }
            Cmd::Apply => {
                self.merge(style)?;
                self.preview = None;
                self.panel.applied();
            }
            _ => {}
        }
        Ok(())
    }
}
pub fn handle(s: &mut State, cmd: Cmd) {
    s.menu = false;
    s.focus = None;
    s.hover = None;
    s.saved = None;
    if let Some(m) = s.manager.as_mut() {
        m.nav_edit = false;
    }
    match cmd {
        Cmd::Open
        | Cmd::Panel(Op::Open)
        | Cmd::Appearance
        | Cmd::Layout
        | Cmd::System
        | Cmd::Portable
        | Cmd::Files
        | Cmd::Browser => {
            if s.manager.is_none() {
                match Manager::new(false) {
                    Ok(m) => s.manager = Some(m),
                    Err(e) => {
                        actions::tell(&e.to_string());
                        return;
                    }
                }
            }
            let m = s.manager.as_mut().unwrap();
            m.edit = false;
            m.replace = None;
            m.popup = None;
            m.nav_query.clear();
            m.panel = Default::default();
            m.extra = None;
            s.browsing = false;
            s.managing = true;
            s.drag = None;
            match cmd {
                Cmd::Panel(Op::Open) => m.scenes(),
                Cmd::Layout | Cmd::System | Cmd::Files | Cmd::Portable => {
                    m.extra = Some(cmd);
                    if cmd == Cmd::Files
                        && let Err(e) = m.load_files()
                    {
                        actions::tell(&e.to_string());
                    }
                    m.login = startup::status();
                }
                Cmd::Appearance => s.managing = false,
                Cmd::Browser => {
                    s.managing = false;
                    s.board = Some(crate::board::Board::load(crate::board::Origin::Home));
                    s.browsing = true;
                }
                _ => {}
            }
        }
        Cmd::Pause => {
            session::tell(session::MSG_PAUSE);
        }
        Cmd::Export | Cmd::Import | Cmd::Apply
            if cmd != Cmd::Apply || s.manager.as_ref().is_some_and(|m| m.restoring.is_some()) =>
        {
            if let Err(e) = preferences::backup(s, cmd) {
                actions::tell(&e.to_string());
            }
        }
        Cmd::Restore => {
            if let Err(e) = session::restore_request() {
                actions::tell(&e.to_string())
            }
        }
        _ => {
            if let Some(mgr) = s.manager.as_mut() {
                if let Err(e) = mgr.work(cmd, s.height, &s.style) {
                    actions::tell(&e.to_string());
                } else if cmd == Cmd::Apply {
                    s.saved = Some(true);
                }
            }
        }
    }
}
const INK: u32 = 0x1b304a;
const MUTED: u32 = 0x526884;
const BLUE: u32 = 0x2264cd;
const WHITE: u32 = 0xffffff;
struct Ui<'a> {
    p: &'a Painter,
    s: &'a State,
    h: &'a mut Hits,
}
impl Ui<'_> {
    fn button(&mut self, a: Rect, cmd: Cmd, label: &str, kind: u8) {
        let action = Action::Apps(cmd);
        let hot = self.s.hover == Some(action);
        let (bg, fg) = match (kind, hot) {
            (2, true) => (0x1d54a4, WHITE),
            (2, false) => (BLUE, WHITE),
            (1, _) => (0xe0edff, 0x1d529f),
            (_, true) => (0xeaf1fa, BLUE),
            _ => (0xf0f4f9, MUTED),
        };
        self.p.fill(a, 7., bg, 1.);
        self.p.text(label, a, 12., fg, kind > 0, true);
        self.h.push((action, a));
    }
}
pub fn draw(p: &Painter, s: &State, w: f32, h: f32, hits: &mut Hits) {
    contents(p, s, w, h, hits);
    if let Some(m) = s.manager.as_ref()
        && let Some(plan) = &m.preview
    {
        preferences::preview(&mut Ui { p, s, h: hits }, plan, w, h);
    }
    if let Some(m) = s.manager.as_ref()
        && let Some(pop) = m.popup.as_ref()
    {
        editor::draw(&mut Ui { p, s, h: hits }, pop, w, h);
    }
}
fn contents(p: &Painter, s: &State, w: f32, h: f32, hits: &mut Hits) {
    let Some(m) = s.manager.as_ref() else { return };
    let mut ui = Ui { p, s, h: hits };
    p.fill(r(0., 0., w, h), 0., 0xf4f7fb, 1.);
    if let Some(cmd) = m.extra {
        if cmd == Cmd::Layout {
            preferences::draw(&mut ui, m, w, h);
            return;
        }
        if cmd == Cmd::Files {
            files::draw(&mut ui, m, w, h);
            return;
        }
        if cmd == Cmd::Portable {
            sources::draw(&mut ui, m, w, h);
            return;
        }
        settings::details(&mut ui, m, w, h, cmd);
        return;
    }
    if m.panel.visible {
        panel::draw(&mut ui, m, w, h);
        return;
    }
    p.text("应用管理", r(24., 15., 138., 33.), 21., INK, true, false);
    let shown = m
        .lib
        .apps
        .iter()
        .enumerate()
        .filter(|(i, a)| m.checked(*i) && (m.scope != 4 || m.lib.steam.games.contains(&a.id)))
        .count();
    p.text(
        &if m.scope == 4 {
            format!("Steam  已选 {shown} / {}", m.lib.steam.games.len())
        } else {
            format!("{shown} 项已勾选")
        },
        r(130., 19., 185., 28.),
        12.,
        MUTED,
        false,
        false,
    );
    ui.button(
        r(w - 257., 16., 235., 32.),
        Cmd::Panel(Op::Open),
        &format!("当前场景   ·   {}    ⌄", m.p.view().name),
        1,
    );
    if w >= 730. {
        settings::login(&mut ui, m, r(w - 411., 16., 138., 32.));
    }
    let steam = m.lib.steam.games.len();
    let filters = if steam > 0 { 454. } else { 350. };
    let query = r(22., 59., w - 56. - filters, 35.);
    p.fill(query, 8., WHITE, 1.);
    p.stroke(query, 8., if m.edit { BLUE } else { 0xd9e2ee }, 1., 1.);
    let text = if m.query.is_empty() {
        if m.edit {
            "输入关键字…"
        } else {
            "搜索应用或分类"
        }
    } else {
        &m.query
    };
    p.text(
        text,
        r(query.x + 13., query.y, query.w - 54., query.h),
        12.5,
        if m.query.is_empty() { MUTED } else { INK },
        false,
        false,
    );
    ui.h.push((Action::Apps(Cmd::Query), query));
    if !m.query.is_empty() {
        ui.button(
            r(query.right() - 32., query.y + 4., 27., 27.),
            Cmd::Clear,
            "×",
            0,
        );
    }
    for (i, n) in ["全部", "已展示", "待归入", "未展示", "待分类"]
        .iter()
        .enumerate()
    {
        ui.button(
            r(w - 22. - filters + i as f32 * 70., 59., 67., 35.),
            Cmd::Filter(i),
            n,
            u8::from(m.scope == i),
        );
    }
    if steam > 0 {
        ui.button(
            r(w - 122., 59., 100., 35.),
            Cmd::Filter(4),
            &format!("Steam 游戏 {steam}"),
            u8::from(m.scope == 4),
        );
    }
    picker::draw(&mut ui, m, w, h);
    if let Some(i) = m.replace {
        ui.h.clear();
        ui.h.push((Action::Apps(Cmd::Choice(usize::MAX)), r(0., 0., w, h)));
        p.fill(r(0., 0., w, h), 0., 0x142840, 0.32);
        let b = r((w - 494.) / 2., (h - 308.) / 2., 494., 308.);
        p.shadow(b, 13., 0.18);
        p.fill(b, 13., WHITE, 1.);
        p.text(
            &format!("更改分类 · {}", m.lib.apps[i].title),
            r(b.x + 22., b.y + 15., 452., 28.),
            15.,
            INK,
            true,
            false,
        );
        for (k, t) in APP_GROUPS.iter().enumerate() {
            let active = *t == m.lib.category(&m.p, &m.lib.apps[i]);
            ui.button(
                r(
                    b.x + 21. + (k % 3) as f32 * 153.,
                    b.y + 55. + (k / 3) as f32 * 47.,
                    144.,
                    37.,
                ),
                Cmd::Choice(k),
                t,
                u8::from(active),
            );
        }
    }
}

#[cfg(test)]
mod navigation_tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    #[test]
    fn switching_pages_keeps_unsaved_choices_and_file_rules() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        }
        {
            let mut s = State {
                manager: Some(Manager::panel_example().unwrap()),
                managing: true,
                ..Default::default()
            };
            handle(&mut s, Cmd::Open);
            s.manager.as_mut().unwrap().p.choose("sample", true);
            handle(&mut s, Cmd::Files);
            handle(&mut s, Cmd::Downloads);
            handle(&mut s, Cmd::Panel(Op::Files));
            handle(&mut s, Cmd::Appearance);
            assert!(!s.managing);
            handle(&mut s, Cmd::System);
            handle(&mut s, Cmd::Open);
            let m = s.manager.as_ref().unwrap();
            let result = m.combine(m.base.clone()).unwrap();
            assert_eq!(result.view().visibility.get("sample"), Some(&true));
            assert_eq!(result.downloads, Some(true));
            assert_eq!(result.view().automatic_files, Some(false));
            assert_eq!(result.views[1].automatic_files, None);
            assert_eq!(m.extra, None);
        }
        unsafe {
            CoUninitialize();
        }
    }
}
