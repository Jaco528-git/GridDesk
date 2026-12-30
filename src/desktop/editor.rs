use super::*;
use crate::desktop::discover;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Login,
    Card,
    Icon,
    Mode,
    Width,
    Split,
    Bar,
    Pattern,
    Dock,
    ResetDock,
    ResetLayout,
    Main(usize),
    Sub(usize),
    File(usize),
    NewGroup(usize),
    RemoveGroup(usize),
    Add,
    Scan,
}
#[derive(Clone)]
pub(super) struct Popup {
    pub(super) tool: Tool,
    pub(super) title: String,
    pub(super) options: Vec<String>,
    pub(super) current: String,
    page: usize,
    name: String,
    error: String,
    pub(super) create: bool,
}
impl Manager {
    pub(super) fn assign_sub(&mut self, i: usize, name: Option<String>) {
        let app = &self.lib.apps[i];
        let cat = self.lib.category(&self.p, app).to_owned();
        let id = app.id.clone();
        let label = name.unwrap_or_else(|| {
            if app.category == cat {
                app.sub.clone()
            } else {
                String::new()
            }
        });
        let view = self.p.view_mut();
        view.subgroups
            .entry(cat.clone())
            .or_default()
            .insert(id, label.clone());
        view.picker_open.insert(cat.clone(), true);
        view.picker_open.insert(format!("{cat}/{label}"), true);
        self.filtered_open.insert(cat.clone(), true);
        self.filtered_open.insert(format!("{cat}/{label}"), true);
    }
    pub(super) fn names(&self, cat: &str) -> Vec<String> {
        let mut list = self.p.view().named.get(cat).cloned().unwrap_or_default();
        for a in &self.lib.apps {
            if self.lib.category(&self.p, a) == cat {
                for sub in [self.sub(a), if a.category == cat { &a.sub } else { "" }] {
                    if !sub.is_empty() && sub != "其他" {
                        list.insert(sub.to_owned());
                    }
                }
            }
        }
        list.into_iter().collect()
    }
    pub(super) fn tool(&mut self, t: Tool) -> DResult<()> {
        let mut pop = Popup {
            tool: t,
            title: String::new(),
            options: Vec::new(),
            current: String::new(),
            page: 0,
            name: String::new(),
            error: String::new(),
            create: true,
        };
        match t {
            Tool::File(i) => {
                let f = &self.files.items[i];
                pop.title = format!("文件分组 · {}", f.title);
                let mut names = FILE_GROUPS
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<std::collections::BTreeSet<_>>();
                names.extend(self.p.view().file_groups.values().cloned());
                pop.options = names.into_iter().collect();
                pop.options.push("恢复自动分类".into());
                pop.current = file_group(self.p.view(), f);
            }
            Tool::Login => {
                pop.create = false;
                pop.title = "登录时显示".into();
                pop.options.push("上次使用".into());
                pop.options
                    .extend(self.p.views.iter().map(|v| v.name.clone()));
                pop.current = self
                    .p
                    .views
                    .iter()
                    .find(|v| Some(v.key) == self.p.login_scene)
                    .map_or("上次使用".into(), |v| v.name.clone());
            }
            Tool::Split => {
                let d = &mut self.p.view_mut().display;
                d.single = !d.single;
                return Ok(());
            }
            Tool::Bar => {
                let d = &mut self.p.view_mut().display;
                d.hide_bar = !d.hide_bar;
                return Ok(());
            }
            Tool::ResetDock => {
                self.p.view_mut().display.widgets.clear();
                return Ok(());
            }
            Tool::ResetLayout => {
                let v = self.p.view_mut();
                v.pins.clear();
                v.rows.clear();
                v.custom_layout = true;
                v.resets
                    .insert(crate::desktop::screens::read()?.signature());
                return Ok(());
            }
            Tool::Card | Tool::Icon | Tool::Mode | Tool::Width | Tool::Pattern | Tool::Dock => {
                self.layout_picker(&mut pop)?;
            }
            Tool::Main(i) | Tool::Sub(i) => {
                let a = &self.lib.apps[i];
                let cat = self.lib.category(&self.p, a);
                if t == Tool::Main(i) {
                    pop.title = format!("更改大类 · {}", a.title);
                    pop.options = APP_GROUPS
                        .iter()
                        .map(|s| s.to_string())
                        .chain(self.p.custom.iter().cloned())
                        .collect();
                    pop.current = cat.into();
                } else {
                    pop.title = format!("移动到小组 · {}", a.title);
                    pop.options = self.names(cat);
                    pop.current = self.sub(a).into();
                    pop.options.push("移出小组".into());
                }
                pop.options.push("恢复自动分类".into());
            }
            Tool::NewGroup(n) => {
                let (parent, _) = self.heading(n).ok_or("分类已变化")?;
                pop.title = format!("新建小组 · {parent}");
                pop.current = parent;
            }
            Tool::RemoveGroup(n) => {
                if let Some((parent, title)) = self.heading(n) {
                    if self
                        .lib
                        .apps
                        .iter()
                        .any(|a| self.lib.category(&self.p, a) == parent && self.sub(a) == title)
                    {
                        return Err("这个小组仍有应用，不能删除。".into());
                    }
                    if let Some(set) = self.p.view_mut().named.get_mut(&parent) {
                        set.remove(&title);
                    }
                }
                return Ok(());
            }
            Tool::Add | Tool::Scan => {
                let added = if t == Tool::Add {
                    let Some(path) = discover::dialog("apps")? else {
                        return Ok(());
                    };
                    if !launchable(&path) {
                        return Err("请选择本地应用或快捷方式".into());
                    }
                    self.p.manual.insert(path.clone());
                    Some(path)
                } else {
                    None
                };
                let mut lib = Library::load()?;
                discover::manual(&mut lib, &self.p.manual);
                self.lib = Rc::new(lib);
                self.query.clear();
                self.scope = 0;
                if let Some(path) = added
                    && let Some(i) = self
                        .lib
                        .apps
                        .iter()
                        .position(|a| a.path.eq_ignore_ascii_case(&path))
                {
                    self.query = self.lib.apps[i].title.clone();
                    self.set(i, true);
                }
                self.reset_filter();
                return Ok(());
            }
        }
        self.popup = Some(pop);
        Ok(())
    }
    pub(super) fn turn_popup(&mut self, next: bool) {
        if let Some(p) = &mut self.popup {
            p.page = if next {
                (p.page + 1).min(p.options.len().saturating_sub(1) / 12)
            } else {
                p.page.saturating_sub(1)
            };
        }
    }
    pub(super) fn type_popup(&mut self, c: char) {
        let Some(p) = self.popup.as_mut() else { return };
        if !p.create {
            return;
        }
        p.error.clear();
        if c == '\r' {
            if let Err(e) = self.pick(None)
                && let Some(p) = self.popup.as_mut()
            {
                p.error = e.to_string();
            }
        } else if c == '\u{8}' {
            p.name.pop();
        } else if !c.is_control() && p.name.chars().count() < 18 {
            p.name.push(c);
        }
    }
    pub(super) fn pick(&mut self, idx: Option<usize>) -> DResult<()> {
        let Some(pop) = self.popup.as_ref() else {
            return Ok(());
        };
        let name = if let Some(n) = idx {
            pop.options.get(n).ok_or("选项已变化")?.clone()
        } else {
            let val = pop.name.trim();
            if !pop.create
                || !griddesk_preview::valid_group(val)
                || val.starts_with('@')
                || ["移出小组", "恢复自动分类", "其他"].contains(&val)
                || pop.options.iter().any(|s| s.eq_ignore_ascii_case(val))
                || matches!(pop.tool, Tool::Main(_)) && FILE_GROUPS.contains(&val)
            {
                self.popup.as_mut().unwrap().error =
                    "请输入不重复的名称，不能使用系统保留名称。".into();
                return Ok(());
            }
            val.to_owned()
        };
        let auto = name == "恢复自动分类";
        match pop.tool {
            Tool::Login => {
                self.p.login_scene = idx
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|n| self.p.views.get(n))
                    .map(|v| v.key);
            }
            Tool::File(i) => {
                if APP_GROUPS.contains(&name.as_str()) || self.p.custom.contains(&name) {
                    return Err("文件组请使用与应用分类不同的名字。".into());
                }
                let id = self.files.items[i].id.clone();
                if auto {
                    self.p.view_mut().file_groups.remove(&id);
                } else {
                    self.p.view_mut().file_groups.insert(id, name);
                }
            }
            Tool::Card | Tool::Icon | Tool::Mode | Tool::Width | Tool::Pattern | Tool::Dock => {
                let t = pop.tool;
                self.choose_layout(t, idx.ok_or("请选择选项")?, name);
            }
            Tool::Main(i) => {
                let a = &self.lib.apps[i];
                if idx.is_none() {
                    if self
                        .p
                        .views
                        .iter()
                        .any(|v| v.file_groups.values().any(|n| n == &name))
                    {
                        return Err("大类不能与文件分组重名".into());
                    }
                    self.p.custom.insert(name.clone());
                }
                if auto {
                    self.p.categories.remove(&a.id);
                } else {
                    self.p.categories.insert(a.id.clone(), name);
                }
                let cat = self.lib.category(&self.p, a).to_string();
                self.p.view_mut().picker_open.insert(cat, true);
            }
            Tool::Sub(i) => {
                let cat = self.lib.category(&self.p, &self.lib.apps[i]).to_string();
                if idx.is_none() {
                    self.p
                        .view_mut()
                        .named
                        .entry(cat)
                        .or_default()
                        .insert(name.clone());
                }
                self.assign_sub(
                    i,
                    if auto {
                        None
                    } else if name == "移出小组" {
                        Some(String::new())
                    } else {
                        Some(name)
                    },
                );
            }
            Tool::NewGroup(_) => {
                let parent = pop.current.clone();
                if self
                    .names(&parent)
                    .iter()
                    .any(|s| s.eq_ignore_ascii_case(&name))
                {
                    self.popup.as_mut().unwrap().error = "小组已存在，可直接选择。".into();
                    return Ok(());
                }
                self.p
                    .view_mut()
                    .named
                    .entry(parent.clone())
                    .or_default()
                    .insert(name);
                self.p.view_mut().picker_open.insert(parent, true);
                self.query.clear();
                self.scope = 0;
                self.reset_filter();
            }
            _ => {}
        }
        self.popup = None;
        Ok(())
    }
}
pub(super) fn draw(ui: &mut Ui<'_>, pop: &Popup, w: f32, h: f32) {
    ui.h.clear();
    let p = ui.p;
    p.fill(r(0., 0., w, h), 0., 0x16253b, 0.33);
    let height = if pop.options.is_empty() {
        210.
    } else {
        119. + pop.options.len().min(12).div_ceil(3) as f32 * 39.
            + if pop.create { 76. } else { 0. }
            + if pop.options.len() > 12 { 32. } else { 0. }
    };
    let b = r((w - 562.) / 2., (h - height) / 2., 562., height);
    p.shadow(b, 13., 0.16);
    p.fill(b, 13., WHITE, 1.);
    let x = b.x + 24.;
    let y = b.y + 18.;
    p.text(&pop.title, r(x, y, 464., 28.), 17., INK, true, false);
    ui.button(r(b.right() - 52., y, 30., 28.), Cmd::Cancel, "×", 0);
    let hint = match pop.tool {
        Tool::Login => "选择 Windows 登录后自动恢复的场景，点击「应用到桌面」保存。",
        Tool::Card | Tool::Icon | Tool::Mode | Tool::Width | Tool::Pattern | Tool::Dock => {
            "只修改当前场景，点击「应用到桌面」保存。"
        }
        Tool::File(_) => "只更改当前场景的显示分组，文件保留在原目录。",
        Tool::Main(_) => "大类在所有场景共用，选好后点击「应用到桌面」。",
        Tool::NewGroup(_) => "建好后，从列表把应用拖到新小组。桌面上至少两项才单独成框。",
        _ => "只调整当前场景的小组，保留应用的勾选状态。",
    };
    p.text(hint, r(x, y + 32., 514., 24.), 12., MUTED, false, false);
    for (k, title) in pop.options.iter().enumerate().skip(pop.page * 12).take(12) {
        let j = k % 12;
        ui.button(
            r(
                x + (j % 3) as f32 * 174.,
                y + 67. + (j / 3) as f32 * 39.,
                166.,
                32.,
            ),
            Cmd::Pick(k),
            title,
            if *title == pop.current { 2 } else { 0 },
        );
    }
    if pop.options.len() > 12 {
        if pop.page > 0 {
            ui.button(r(x, y + 225., 68., 26.), Cmd::PickPage(false), "上一页", 0);
        }
        if (pop.page + 1) * 12 < pop.options.len() {
            ui.button(
                r(x + 446., y + 225., 68., 26.),
                Cmd::PickPage(true),
                "下一页",
                0,
            );
        }
    }
    let line = b.bottom() - 80.;
    if pop.create {
        let main = matches!(pop.tool, Tool::Main(_));
        let field = r(x, line, 376., 36.);
        p.fill(field, 7., 0xf7faff, 1.);
        p.stroke(field, 7., BLUE, 0.9, 1.);
        let hint = if main {
            "输入新大类名称"
        } else {
            "输入新小组名称"
        };
        p.text(
            if pop.name.is_empty() { hint } else { &pop.name },
            r(x + 12., line, 354., 36.),
            13.,
            if pop.name.is_empty() { MUTED } else { INK },
            false,
            false,
        );
        ui.button(
            r(x + 388., line, 126., 36.),
            Cmd::Create,
            if matches!(pop.tool, Tool::NewGroup(_)) {
                "创建小组"
            } else {
                "新建并移入"
            },
            2,
        );
    }
    p.text(
        &pop.error,
        r(x, line + 40., 514., 25.),
        12.,
        0xb23935,
        false,
        false,
    );
}
