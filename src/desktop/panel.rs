//! Scene editing shares the application picker's draft. No writes before Apply.
use super::*;
use crate::desktop::data::NAME_LIMIT;
const PER: usize = 6;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Open,
    Back,
    Select(usize),
    Page(bool),
    New,
    Duplicate,
    Rename,
    Remove,
    Confirm,
    Cancel,
    Name,
    City,
    Online,
    Files,
}
#[derive(Clone, Default)]
pub(super) struct Panel {
    pub visible: bool,
    at: usize,
    pub edit: Option<Op>,
    text: String,
    field: Option<Op>,
    select_all: bool,
    pub(super) remove: bool,
    error: String,
}
impl Panel {
    pub fn open(&mut self, p: &Prefs) {
        *self = Self {
            visible: true,
            at: p.scene / PER * PER,
            ..Default::default()
        };
    }
    fn select(&mut self, n: usize, p: &mut Prefs) {
        if n < p.views.len() {
            p.scene = n;
            self.open(p);
        }
    }
    pub fn page(&mut self, forward: bool, n: usize) {
        self.at = if forward {
            (self.at + PER).min(n.saturating_sub(1) / PER * PER)
        } else {
            self.at.saturating_sub(PER)
        };
    }
    pub fn typing(&self) -> bool {
        self.visible && self.field.is_some()
    }
    pub fn applied(&mut self) {
        self.field = None;
        self.select_all = false;
        self.error.clear();
    }
    pub fn key(&mut self, c: char, p: &mut Prefs) {
        if c == '\r' {
            if let Err(e) = self.commit(p) {
                self.error = e.to_string();
            }
            self.field = None;
            return;
        }
        let (buf, max) = match self.field {
            Some(Op::Name) => (&mut self.text, NAME_LIMIT),
            Some(Op::City) => (&mut p.weather.city, 60),
            _ => return,
        };
        self.error.clear();
        if c == '\u{1}' {
            self.select_all = true;
            return;
        }
        if c.is_control() && c != '\u{8}' {
            return;
        }
        if self.select_all {
            buf.clear();
            self.select_all = false;
        }
        if c == '\u{8}' {
            buf.pop();
        } else if buf.chars().count() < max {
            buf.push(c);
        }
    }
    pub fn escape(&mut self) {
        if self.edit.is_some() || self.remove || self.field.is_some() {
            self.field = None;
            self.edit = None;
            self.remove = false;
            self.error.clear();
        } else {
            self.visible = false;
        }
    }
    pub fn commit(&mut self, p: &mut Prefs) -> DResult<()> {
        match self.edit {
            Some(Op::New) => p.create(&self.text, false)?,
            Some(Op::Duplicate) => p.create(&self.text, true)?,
            Some(Op::Rename) => p.rename(&self.text)?,
            _ => {
                self.field = None;
                return Ok(());
            }
        }
        self.open(p);
        Ok(())
    }
    pub fn act(&mut self, op: Op, p: &mut Prefs, lib: &Library) -> DResult<()> {
        self.error.clear();
        self.select_all = false;
        self.field = None;
        match op {
            Op::Open => self.open(p),
            Op::Back => {
                self.commit(p)?;
                self.visible = false;
            }
            Op::Select(i) => self.select(i, p),
            Op::Page(forward) => self.page(forward, p.views.len()),
            Op::New | Op::Duplicate | Op::Rename => {
                self.edit = Some(op);
                self.text = if op == Op::Rename {
                    p.view().name.clone()
                } else {
                    String::new()
                };
                self.field = Some(Op::Name);
                self.select_all = true;
            }
            Op::Remove => self.remove = true,
            Op::Confirm if self.remove => {
                p.remove_current()?;
                self.open(p);
            }
            Op::Confirm => {
                if let Err(e) = self.commit(p) {
                    self.error = e.to_string();
                    self.field = Some(Op::Name);
                }
            }
            Op::Cancel => self.open(p),
            Op::Name | Op::City => {
                self.field = Some(op);
                self.select_all = true;
            }
            Op::Online => {
                p.weather.online = !p.weather.online;
                if p.weather.online && p.weather.city.is_empty() {
                    self.field = Some(Op::City);
                }
            }
            Op::Files => {
                let auto = p
                    .view()
                    .automatic_files
                    .unwrap_or(p.view().origin(lib).files);
                p.view_mut().file_rules.clear();
                p.view_mut().automatic_files = Some(!auto);
            }
        }
        Ok(())
    }
}
fn field(ui: &mut Ui<'_>, panel: &Panel, op: Op, b: Rect, value: &str, hint: &str) {
    let active = panel.field == Some(op);
    let p = ui.p;
    p.fill(
        b,
        7.,
        if active && panel.select_all && !value.is_empty() {
            0xdcecff
        } else {
            0xf5f8fc
        },
        1.,
    );
    p.stroke(
        b,
        7.,
        if active { BLUE } else { 0xdbe5f1 },
        1.,
        if active { 1.5 } else { 1. },
    );
    let text = if active && !panel.select_all {
        format!("{value}│")
    } else if value.is_empty() {
        hint.into()
    } else {
        value.into()
    };
    p.text(
        &text,
        r(b.x + 11., b.y, b.w - 21., b.h),
        13.,
        if value.is_empty() { MUTED } else { INK },
        false,
        false,
    );
    ui.h.push((Action::Apps(Cmd::Panel(op)), b));
}
fn switch(ui: &mut Ui<'_>, op: Op, label: &str, b: Rect, on: bool) {
    let p = ui.p;
    p.text(label, r(b.x, b.y, b.w - 46., b.h), 13., INK, true, false);
    p.fill(
        r(b.right() - 37., b.cy() - 10., 37., 20.),
        10.,
        if on { BLUE } else { 0xb4c0cf },
        1.,
    );
    p.disk(
        b.right() - if on { 10. } else { 27. },
        b.cy(),
        7.,
        WHITE,
        1.,
    );
    ui.h.push((Action::Apps(Cmd::Panel(op)), b));
}
pub(super) fn draw(ui: &mut Ui<'_>, m: &Manager, w: f32, h: f32) {
    let p = ui.p;
    let draft = &m.p;
    let panel = &m.panel;
    let left = (w * 0.33).clamp(216., 296.);
    let x = 22. + left + 14.;
    let rw = w - 22. - x;
    let y = 64.;
    let ph = h - 141.;
    let dx = x + 20.;
    let dw = rw - 40.;
    p.text("场景与天气", r(22., 13., 195., 35.), 21., INK, true, false);
    p.text(
        "为每个场景单独记住应用、文件规则和卡片位置",
        r(164., 18., w - 180., 28.),
        12.,
        MUTED,
        false,
        false,
    );
    for area in [r(22., y, left, ph), r(x, y, rw, ph)] {
        p.fill(area, 12., WHITE, 1.);
        p.stroke(area, 12., 0xe1e8f1, 1., 1.);
    }
    p.text(
        &format!("我的场景   {}", draft.views.len()),
        r(39., y + 10., left - 120., 24.),
        13.,
        MUTED,
        true,
        false,
    );
    ui.button(
        r(left - 69., y + 8., 78., 28.),
        Cmd::Panel(Op::New),
        "+ 新建",
        1,
    );
    let row = ((ph - 98.) / PER as f32).min(47.);
    for (i, v) in draft.views.iter().enumerate().skip(panel.at).take(PER) {
        let b = r(
            32.,
            y + 46. + (i - panel.at) as f32 * row,
            left - 20.,
            row - 4.,
        );
        let act = Action::Apps(Cmd::Panel(Op::Select(i)));
        let on = i == draft.scene;
        if on || ui.s.hover == Some(act) {
            p.fill(b, 8., if on { 0xe7f0ff } else { 0xf1f5fa }, 1.);
        }
        if on {
            p.polyline(
                &[
                    (b.x + 11., b.cy()),
                    (b.x + 15., b.cy() + 4.),
                    (b.x + 23., b.cy() - 4.),
                ],
                BLUE,
                1.9,
            );
        }
        p.text(
            &v.name,
            r(b.x + 33., b.y, b.w - 43., b.h),
            14.,
            if on { BLUE } else { INK },
            on,
            false,
        );
        ui.h.push((act, b));
    }
    if draft.views.len() > PER {
        let fy = y + ph - 41.;
        if panel.at > 0 {
            ui.button(r(35., fy, 42., 28.), Cmd::Panel(Op::Page(false)), "‹", 0);
        }
        p.text(
            &format!(
                "{} / {}",
                panel.at / PER + 1,
                draft.views.len().div_ceil(PER)
            ),
            r(79., fy, left - 114., 28.),
            12.,
            MUTED,
            false,
            true,
        );
        if panel.at + PER < draft.views.len() {
            ui.button(
                r(left - 33., fy, 42., 28.),
                Cmd::Panel(Op::Page(true)),
                "›",
                0,
            );
        }
    }
    let v = draft.view();
    let spread = ((ph - 329.) / 4.).clamp(0., 17.);
    let ty = y + 13.;
    p.text(&v.name, r(dx, ty, dw - 192., 32.), 17., INK, true, false);
    for (i, (op, t)) in [
        (Op::Duplicate, "复制"),
        (Op::Rename, "改名"),
        (Op::Remove, "移除"),
    ]
    .into_iter()
    .enumerate()
    {
        if op == Op::Remove && draft.views.len() == 1 {
            continue;
        }
        ui.button(
            r(dx + dw - 184. + i as f32 * 63., ty, 58., 30.),
            Cmd::Panel(op),
            t,
            0,
        );
    }
    let sy = ty + 49. + spread;
    let auto = v.automatic_files.unwrap_or(v.origin(&m.lib).files);
    switch(
        ui,
        Op::Files,
        "自动展示文件和文件夹",
        r(dx, sy, dw, 30.),
        auto,
    );
    p.text(
        if auto {
            "桌面和已启用目录中的新文件会自动归类。"
        } else {
            "只显示指定的文件，应用仍按勾选展示。"
        },
        r(dx, sy + 31., dw, 23.),
        12.,
        MUTED,
        false,
        false,
    );
    let wy = sy + 82. + spread;
    p.fill(r(dx, wy - 14., dw, 1.), 0., 0xe5eaf1, 1.);
    switch(
        ui,
        Op::Online,
        "联网天气",
        r(dx, wy, dw, 30.),
        draft.weather.online,
    );
    p.text("城市", r(dx, wy + 46., 51., 34.), 13., MUTED, false, false);
    field(
        ui,
        panel,
        Op::City,
        r(dx + 46., wy + 44., dw - 46., 36.),
        &draft.weather.city,
        "输入城市名称",
    );
    p.text(
        "天气由 Open-Meteo 提供  ·  所有场景共用",
        r(dx, wy + 93. + spread, dw, 22.),
        11.5,
        MUTED,
        false,
        false,
    );
    p.text(
        if draft.weather.online {
            "按城市查询，每小时更新，不使用设备定位。"
        } else {
            "已关闭联网，右上角显示本地日期。"
        },
        r(dx, wy + 116. + spread, dw, 23.),
        11.5,
        MUTED,
        false,
        false,
    );
    let foot = h - 58.;
    ui.button(
        r(22., foot, 119., 36.),
        Cmd::Panel(Op::Back),
        "返回应用管理",
        0,
    );
    p.text(
        "设置在应用后保存",
        r(155., foot, w - 370., 36.),
        12.,
        MUTED,
        false,
        false,
    );
    ui.button(
        r(w - 185., foot, 163., 36.),
        Cmd::Apply,
        if ui.s.saved == Some(true) {
            "已应用"
        } else {
            "应用到桌面"
        },
        2,
    );
    if panel.remove || panel.edit.is_some() {
        ui.h.clear();
        p.fill(r(0., 0., w, h), 0., 0x203551, 0.34);
        let b = r((w - 404.) * 0.5, (h - 202.) * 0.5, 404., 202.);
        p.shadow(b, 14., 0.18);
        p.fill(b, 14., WHITE, 1.);
        let heading = match panel.edit {
            Some(Op::New) => "新建空白场景",
            Some(Op::Duplicate) => "复制当前场景",
            Some(Op::Rename) => "修改场景名称",
            _ => "移除当前场景",
        };
        p.text(
            heading,
            r(b.x + 22., b.y + 14., 360., 32.),
            17.,
            INK,
            true,
            false,
        );
        if panel.remove {
            p.text(
                &format!("移除「{}」的布局和显示设置？", v.name),
                r(b.x + 22., b.y + 51., 360., 36.),
                13.,
                INK,
                false,
                false,
            );
        } else {
            field(
                ui,
                panel,
                Op::Name,
                r(b.x + 22., b.y + 55., 360., 37.),
                &panel.text,
                "输入场景名称，最多 18 个字",
            );
        }
        let hint = match panel.edit {
            Some(Op::New) => "从空白开始，随后可勾选应用和开启文件显示。",
            Some(Op::Duplicate) => "保留布局和勾选，之后可独立调整。",
            Some(Op::Rename) => "改名会保留当前场景的设置。",
            _ => "只移除场景设置，应用和原文件都会保留。",
        };
        let bad = !panel.error.is_empty();
        p.text(
            if bad { &panel.error } else { hint },
            r(b.x + 22., b.y + 101., 360., 22.),
            12.,
            if bad { 0xb53644 } else { MUTED },
            false,
            false,
        );
        ui.button(
            r(b.x + 187., b.y + 146., 91., 35.),
            Cmd::Panel(Op::Cancel),
            "取消",
            0,
        );
        ui.button(
            r(b.x + 288., b.y + 146., 94., 35.),
            Cmd::Panel(Op::Confirm),
            if panel.remove {
                "移除场景"
            } else {
                "确定"
            },
            2,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scenes_edit_only_the_current_draft() {
        let mut p = Prefs::default();
        let lib = Library::default();
        p.choose("a", true);
        let original = p.view().clone();
        let mut ui = Panel::default();
        ui.open(&p);
        ui.act(Op::Duplicate, &mut p, &lib).unwrap();
        for c in "加班".chars() {
            ui.key(c, &mut p);
        }
        ui.act(Op::Confirm, &mut p, &lib).unwrap();
        assert_eq!(p.view().name, "加班");
        assert!(p.view().visibility["a"]);
        ui.act(Op::Rename, &mut p, &lib).unwrap();
        ui.key('家', &mut p);
        ui.key('\r', &mut p);
        ui.act(Op::Files, &mut p, &lib).unwrap();
        p.choose("a", false);
        assert_eq!(p.view().name, "家");
        assert_eq!(p.views[0], original);
        ui.act(Op::Remove, &mut p, &lib).unwrap();
        ui.escape();
        assert_eq!(p.views.len(), 3);
        ui.act(Op::Remove, &mut p, &lib).unwrap();
        ui.act(Op::Confirm, &mut p, &lib).unwrap();
        assert_eq!(p.views.len(), 2);
    }
    #[test]
    fn many_scenes_remain_reachable() {
        let mut p = Prefs::default();
        let lib = Library::default();
        for n in 2..SCENE_LIMIT {
            p.create(&format!("场景{n}"), false).unwrap();
        }
        let mut ui = Panel::default();
        ui.open(&p);
        assert!(ui.at + PER >= p.views.len());
        ui.act(Op::Select(2), &mut p, &lib).unwrap();
        assert_eq!(ui.at, 0);
        ui.page(true, p.views.len());
        assert_eq!(ui.at, PER);
        ui.act(Op::Online, &mut p, &lib).unwrap();
        for c in "北方".chars() {
            ui.key(c, &mut p);
        }
        assert!(p.weather.enabled());
        ui.act(Op::Online, &mut p, &lib).unwrap();
        assert!(!p.weather.enabled());
    }
}
