//! The preview, hit testing and exported image all share the same view functions.
use crate::{graphics::Painter, icons, layout::*};
const INK: u32 = 0x172943;
const MID: u32 = 0x4c617c;
const LINE: u32 = 0xe0e7f0;
const BRAND: u32 = 0x2867ca;
const WHITE: u32 = 0xffffff;
pub type Hits = Vec<(Action, Rect)>;

pub fn frame(
    p: &Painter,
    s: &State,
    w: f32,
    h: f32,
    only_card: bool,
) -> windows::core::Result<Hits> {
    if !only_card && s.manager.is_some() {
        let offset = crate::desktop::manager::RAIL;
        p.origin_x(offset);
        let content = page_frame(p, s, w - offset, h, false);
        p.origin_x(0.);
        let mut hits = content?;
        for (_, area) in &mut hits {
            area.x += offset;
        }
        crate::desktop::manager::rail(p, s, h, &mut hits);
        return Ok(hits);
    }
    page_frame(p, s, w, h, only_card)
}
fn page_frame(
    p: &Painter,
    s: &State,
    w: f32,
    h: f32,
    only_card: bool,
) -> windows::core::Result<Hits> {
    let mut hits = vec![];
    let canvas = if only_card {
        r(0., 0., w, h)
    } else {
        stage(w, h)
    };
    if s.managing {
        crate::desktop::manager::draw(p, s, w, h, &mut hits);
    } else {
        p.wallpaper(canvas, s.mood)?;
        if let Some(board) = s.board.as_ref().filter(|_| s.browsing) {
            crate::board::draw(p, s, board, canvas, &mut hits);
        } else {
            if !only_card {
                draw_toolbar(p, s, canvas, &mut hits);
                settings(p, s, canvas, &mut hits)
            }
            let c = Card::new(s, canvas);
            if s.drag.is_some_and(|d| matches!(d, Drag::Pane(..))) {
                let mut next = s.clone();
                next.reposition(c.outer.x, c.outer.y, canvas, true);
                let target = Card::new(&next, canvas).outer;
                p.stroke(
                    target.pad(-3.),
                    s.style.get(Metric::Corner) as f32 + 2.,
                    0xc1f5ff,
                    0.94,
                    1.5,
                );
            }
            draw_card(p, s, &c, &mut hits);
            if s.menu {
                popup(p, s, &c, canvas, &mut hits)
            }
        }
    }
    if let Some(focus) = s.focus
        && let Some((_, a)) = hits.iter().rev().find(|(action, _)| *action == focus)
    {
        p.stroke(a.pad(1.), 5., 0x1454ac, 1., 1.6);
    }
    Ok(hits)
}

fn draw_toolbar(p: &Painter, s: &State, stage: Rect, hits: &mut Hits) {
    let tabs = r(20., 19., 276., 35.);
    p.glass(tabs, 10., 0xeef6ff, 0.69);
    for (j, page) in PAGES.into_iter().enumerate() {
        let a = r(tabs.x + 3. + j as f32 * 67.5, tabs.y + 3., 67., 29.);
        let selected = s.page == page;
        if selected {
            p.shadow(a, 7., 0.08);
            p.fill(a, 7., WHITE, 0.96);
        } else if s.hover == Some(Action::Tab(j)) {
            p.fill(a, 7., WHITE, 0.4);
        }
        p.text(
            page.name(),
            a,
            12.5,
            if selected { 0x184d93 } else { 0x30475d },
            selected,
            true,
        );
        hits.push((Action::Tab(j), a));
    }
    let badge = r(stage.right() - 96., 19., 76., 35.);
    let open = Action::Board(crate::board::Cmd::Open);
    let label = if s.board.as_ref().is_some_and(|b| {
        matches!(
            b.origin,
            crate::board::Origin::Plan | crate::board::Origin::Demo
        )
    }) {
        "查看方案"
    } else {
        "本机文件"
    };
    let hot = s.hover == Some(open) || s.focus == Some(open);
    p.glass(badge, 9., 0xeef6ff, if hot { 0.96 } else { 0.81 });
    p.text(
        label,
        r(badge.x + 2., badge.y, 58., badge.h),
        11.8,
        0x174880,
        true,
        true,
    );
    p.polyline(
        &[
            (badge.x + 60., badge.cy() - 3.5),
            (badge.x + 63.5, badge.cy()),
            (badge.x + 60., badge.cy() + 3.5),
        ],
        0x174880,
        1.5,
    );
    hits.push((open, badge));
    if hot {
        let tip = r(badge.right() - 164., badge.bottom() + 5., 164., 26.);
        p.fill(tip, 6., 0x122339, 0.94);
        p.text(
            if label == "本机文件" {
                "只读查看桌面与下载"
            } else {
                "返回分组方案预览"
            },
            tip,
            11.5,
            WHITE,
            false,
            true,
        );
    }
    let y = stage.h - 36.;
    let mat = r(18., y - 20., 147., 40.);
    p.glass(mat, 11., 0x152941, 0.35);
    for (j, title) in ["晨湖", "松青", "暮色"].iter().enumerate() {
        let a = r(22. + j as f32 * 46., y - 16., 46., 32.);
        let col = crate::art::PALETTES[j];
        let swatch = r(a.x + 5., a.y + 4., 36., 24.);
        p.shade(swatch, 5., col[0], col[1], 1.);
        p.fill(r(swatch.x, swatch.y + 14., 36., 10.), 4., col[4], 1.);
        p.disk(swatch.x + 26., swatch.y + 8., 2.8, col[8], 1.);
        p.polygon(
            &[
                (swatch.x, swatch.y + 14.),
                (swatch.x + 10., swatch.y + 9.),
                (swatch.x + 23., swatch.y + 16.),
                (swatch.right(), swatch.y + 11.),
                (swatch.right(), swatch.y + 20.),
                (swatch.x, swatch.y + 20.),
            ],
            col[6],
            0.9,
        );
        if s.mood == j {
            p.stroke(swatch.pad(-1.5), 6.5, WHITE, 1., 1.7);
        } else if s.hover == Some(Action::Mood(j)) {
            p.stroke(swatch.pad(-1.5), 6., WHITE, 0.65, 1.);
        }
        if s.hover == Some(Action::Mood(j)) || s.focus == Some(Action::Mood(j)) {
            let tip = r(a.x - 4., a.y - 34., 54., 25.);
            p.fill(tip, 6., 0x122339, 0.88);
            p.text(title, tip, 11., WHITE, false, true);
        }
        hits.push((Action::Mood(j), a));
    }
    let measure = if let Some(i) = s.selected {
        format!(
            "{}  ·  {}",
            if s.page == Page::Media {
                "已选中"
            } else {
                s.page.group(i / 4)
            },
            s.page.names()[i]
        )
    } else if matches!(s.drag, Some(Drag::Pane(..))) {
        "松开吸附到网格".to_owned()
    } else {
        format!(
            "示例  {} 项   4 × {}    336 × {}",
            s.shown(),
            s.shown().div_ceil(4),
            s.card_height()
        )
    };
    let stamp = r(stage.w - 214., y - 15., 194., 30.);
    p.fill(stamp, 8., 0x12253f, 0.45);
    p.text(&measure, stamp, 12., WHITE, false, true);
}

fn draw_card(p: &Painter, s: &State, card: &Card, hits: &mut Hits) {
    let b = card.outer;
    let st = &s.style;
    let radius = st.get(Metric::Corner) as f32;
    let dark = st.tint == 5;
    let tint = TINTS[st.tint].0;
    let fg = if dark { 0xf7faff } else { 0x142439 };
    let hint = if dark { 0xf1f6ff } else { 0x203955 };
    p.glass(b, radius, tint, st.get(Metric::Opacity) as f32 / 100.);
    let top = card.title;
    hits.push((Action::Move, top));
    icons::heading(p, r(b.x + 12., b.y + 5., 15., 15.), s.page, fg);
    let heading = if s.page == Page::Media {
        r(b.x + 37., b.y, b.w - 74., top.h)
    } else {
        r(b.x + 30., b.y, 106., top.h)
    };
    p.title(s.page.name(), heading, st.get(Metric::Title) as f32, fg);
    if s.page != Page::Media {
        let n = s.count;
        for (j, label) in [
            format!("全部 {n}"),
            format!("桌面 {}", n.div_ceil(2)),
            format!("下载 {}", n / 2),
        ]
        .into_iter()
        .enumerate()
        {
            let a = r(b.right() - 193. + j as f32 * 51., b.y + 2., 50., 21.);
            let on = s.source == j;
            let act = Action::Source(j);
            if on || s.hover == Some(act) {
                p.fill(
                    a,
                    5.,
                    if dark { 0x061c36 } else { 0x2663be },
                    if on { 0.19 } else { 0.07 },
                );
            }
            p.text(
                &label,
                a,
                11.,
                if on && !dark && st.get(Metric::Opacity) >= 55 {
                    0x164e96
                } else {
                    fg
                },
                on,
                true,
            );
            hits.push((act, a));
        }
    }
    let btn = r(b.right() - 35., b.y + 1., 27., 23.);
    if s.hover == Some(Action::Menu) || s.menu {
        p.fill(btn.pad(1.), 5., fg, 0.09);
    }
    for j in -1..=1 {
        p.disk(btn.cx() + j as f32 * 5.5, btn.cy(), 1.42, fg, 0.85)
    }
    hits.push((Action::Menu, btn));
    for (i, &area) in card.sections.iter().enumerate() {
        let accent = match (i, dark) {
            (0, false) => 0x3e8ad9,
            (0, true) => 0x87c7ff,
            (_, false) => 0xc8607a,
            (_, true) => 0xffafc1,
        };
        p.fill(
            area,
            radius.min(6.),
            if i == 0 { 0xecf7ff } else { 0xffeef4 },
            if dark { 0.065 } else { 0.31 },
        );
        p.stroke(area.pad(0.45), radius.min(6.), WHITE, 0.44, 0.85);
        p.fill(r(area.x + 6., area.y, area.w - 12., 1.6), 0.8, accent, 0.86);
        p.title(
            s.page.group(i),
            Card::caption(area),
            st.get(Metric::Subtitle) as f32,
            hint,
        );
    }
    let names = s.page.names();
    for &cell in &card.cells {
        let a = cell.rect;
        let selected = s.selected == Some(cell.id);
        let action = Action::Select(cell.id);
        if selected || s.hover == Some(action) {
            let rect = a.pad(1.);
            p.fill(
                rect,
                5.,
                if dark { 0xd9ebff } else { 0x609ae5 },
                if selected { 0.22 } else { 0.1 },
            );
            if selected {
                p.stroke(rect, 5., if dark { 0xc9e6ff } else { 0x296bc7 }, 0.79, 1.)
            }
        }
        icons::item(p, cell.icon(st), s.page, cell.id);
        p.text(names[cell.id], cell.label(st), 11., fg, false, true);
        hits.push((action, a));
    }
}

fn check(p: &Painter, x: f32, y: f32, c: u32) {
    p.polyline(
        &[(x - 4.6, y), (x - 1.25, y + 3.3), (x + 4.8, y - 3.5)],
        c,
        1.7,
    )
}
fn settings(p: &Painter, s: &State, stage: Rect, hits: &mut Hits) {
    let root = r(stage.w, 0., SIDE, stage.h);
    let x = root.x + 22.;
    let width = root.w - 44.;
    let center = root.cx();
    p.fill(root, 0., 0xfafbfd, 1.);
    p.fill(r(root.x, 0., 1., root.h), 0., LINE, 1.);
    let start = if root.h < 515. { 17. } else { 24. };
    p.text("卡片外观", r(x, start, width, 26.), 19., INK, true, false);
    let reset = r(root.right() - 74., start - 1., 56., 28.);
    if s.hover == Some(Action::Reset) {
        p.fill(reset, 6., 0xdeeaff, 0.9);
    }
    p.text("重置", reset, 12.5, BRAND, false, true);
    hits.push((Action::Reset, reset));
    let mode = r(x, start + 42., width, 37.);
    p.fill(mode, 9., 0xe9eef5, 1.);
    for (n, label) in ["浅雾分栏", "极简平铺"].iter().enumerate() {
        let a = r(
            x + 3. + n as f32 * (width - 6.) * 0.5,
            mode.y + 3.,
            (width - 6.) * 0.5,
            31.,
        );
        let on = s.style.grouped == (n == 0);
        let action = Action::Mode(n == 0);
        let col = if on { 0x22569d } else { MID };
        if on {
            p.shadow(a, 7., 0.065);
            p.fill(a, 7., WHITE, 1.)
        } else if s.hover == Some(action) {
            p.fill(a, 7., WHITE, 0.35)
        }
        let at = a.x + 15.;
        let yy = a.cy() - 6.;
        if n == 0 {
            for k in [0., 7.] {
                p.stroke(r(at + k, yy, 5., 12.), 1., col, 0.9, 1.3)
            }
        } else {
            for dx in [0., 7.] {
                for dy in [0., 7.] {
                    p.fill(r(at + dx, yy + dy, 5., 5.), 1., col, 0.88)
                }
            }
        }
        p.text(label, r(at + 20., a.y, 74., a.h), 12.5, col, on, false);
        hits.push((action, a));
    }
    let tint_y = mode.bottom() + if root.h < 515. { 11. } else { 22. };
    p.text("底色", r(x, tint_y, 92., 18.), 13., INK, true, false);
    p.text(
        TINTS[s.style.tint].1,
        r(root.right() - 53., tint_y, 33., 18.),
        12.,
        MID,
        false,
        true,
    );
    for (i, &(color, _)) in TINTS.iter().enumerate() {
        let cx = x + 14. + (width - 28.) * i as f32 / 5.;
        let cy = tint_y + 40.;
        let a = r(cx - 17., cy - 17., 34., 34.);
        p.disk(cx, cy, 12., color, 1.);
        p.stroke(r(cx - 12., cy - 12., 24., 24.), 12., 0x647890, 0.30, 1.);
        if s.style.tint == i {
            p.ring(cx, cy, 15., BRAND, 1.7);
            check(p, cx, cy, if i == 5 { WHITE } else { BRAND });
        } else if s.hover == Some(Action::Tint(i)) {
            p.ring(cx, cy, 14., 0x91aace, 1.3);
        }
        hits.push((Action::Tint(i), a));
    }
    let first = tint_y + if root.h < 515. { 64. } else { 78. };
    let clearance = if root.h < 530. { 8. } else { 29. };
    let spacing = ((root.h - 58. - clearance - first - 51.) / (METRICS.len() - 1) as f32).min(72.);
    for (i, m) in METRICS.into_iter().enumerate() {
        let y = first + spacing * i as f32;
        let value = s.style.get(m);
        let (lo, hi) = m.range();
        let t = (value - lo) as f32 / (hi - lo) as f32;
        p.text(m.label(), r(x, y, 154., 20.), 13., INK, false, false);
        p.fill(r(root.right() - 75., y - 1., 53., 22.), 5., 0xeef2f8, 1.);
        p.text(
            &m.format(value),
            r(root.right() - 75., y - 1., 53., 22.),
            12.,
            0x3c5576,
            false,
            true,
        );
        let track = r(x + 6., y + (spacing - 24.).min(25.), width - 12., 24.);
        let cx = track.x + t * track.w;
        let cy = track.cy();
        p.fill(r(track.x, cy - 2., track.w, 4.), 2., 0xdce5ef, 1.);
        p.fill(r(track.x, cy - 2., track.w * t, 4.), 2., 0x4381df, 1.);
        let active = s.hover == Some(Action::Slider(m))
            || matches!(s.drag,Some(Drag::Slider(metric,_))if m==metric);
        if active {
            p.disk(cx, cy, 12., 0x478ce7, 0.15);
        }
        p.disk(cx, cy + 1., 8.6, 0x294477, 0.13);
        p.disk(cx, cy, 8., WHITE, 1.);
        p.disk(cx, cy, 5.2, BRAND, 1.);
        hits.push((Action::Slider(m), track));
    }
    let running = crate::desktop::active();
    let group_button = r(x, root.h - 58., 81., 36.);
    let manage = Action::Apps(crate::desktop::manager::Cmd::Open);
    p.fill(
        group_button,
        8.,
        if s.hover == Some(manage) {
            0xd5e7ff
        } else {
            0xe7effb
        },
        1.,
    );
    p.text("返回主页", group_button, 12.5, 0x2053a0, true, true);
    hits.push((manage, group_button));
    let button = r(x + 88., root.h - 58., width - 88., 36.);
    let label = match s.saved {
        Some(true) if running => "已应用 · 再次更新",
        Some(false) => "重试应用",
        _ if running => "更新桌面",
        _ => "应用到桌面",
    };
    let col = if s.saved == Some(false) {
        0xaf3646
    } else if s.hover == Some(Action::Save) {
        0x1856b3
    } else {
        0x276bd4
    };
    p.fill(button, 8., col, 1.);
    p.text(label, button, 13., WHITE, true, true);
    hits.push((Action::Save, button));
    let gap = button.y - (first + spacing * (METRICS.len() - 1) as f32 + 51.);
    if gap >= 24. {
        let y = button.y - gap * 0.52;
        p.text(
            if running {
                "已在桌面显示 · 点此还原桌面"
            } else {
                "当前为示例，应用时使用本机项目"
            },
            r(center - width * 0.5, y - 10., width, 20.),
            11.5,
            MID,
            false,
            true,
        );
        if running {
            hits.push((
                Action::Apps(crate::desktop::manager::Cmd::Restore),
                r(center - width * 0.5, y - 10., width, 20.),
            ));
        }
    }
}

fn popup(p: &Painter, s: &State, c: &Card, canvas: Rect, hits: &mut Hits) {
    let area = r(
        c.outer.right() - 151.,
        (c.outer.y + 25.).min(canvas.bottom() - 154.),
        146.,
        148.,
    );
    p.shadow(area, 10., 0.22);
    p.fill(area, 10., 0xfcfdff, 1.);
    p.stroke(area, 10., LINE, 1., 1.);
    p.text(
        "示例数量",
        r(area.x + 13., area.y + 4., 115., 21.),
        11.5,
        MID,
        true,
        false,
    );
    for (i, (action, label)) in [
        (Action::Count(5), "5 项"),
        (Action::Count(6), "6 项"),
        (Action::Count(8), "8 项"),
        (Action::Position, "卡片居中"),
    ]
    .into_iter()
    .enumerate()
    {
        let b = r(
            area.x + 5.,
            area.y + 26. + i as f32 * 28. + if i == 3 { 4. } else { 0. },
            136.,
            27.,
        );
        if i == 3 {
            p.fill(r(b.x + 5., b.y - 2.5, b.w - 10., 1.), 0., LINE, 1.)
        }
        let current = action == Action::Count(s.count);
        if s.hover == Some(action) || current {
            p.fill(b, 6., if current { 0xe3efff } else { 0xf0f4f8 }, 1.)
        }
        p.text(
            label,
            b.shift(9., 0.),
            12.5,
            if current { BRAND } else { INK },
            false,
            false,
        );
        if current {
            check(p, b.right() - 14., b.cy(), BRAND)
        }
        hits.push((action, b));
    }
}
