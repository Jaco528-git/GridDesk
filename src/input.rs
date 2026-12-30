use crate::layout::*;
use crate::view::Hits;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn style_path() -> io::Result<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| io::Error::other("LOCALAPPDATA unavailable"))?;
    Ok(PathBuf::from(local)
        .join("GridDeskPreview2")
        .join("appearance-v1.txt"))
}
pub(crate) fn encode(st: &Style) -> String {
    let [opacity, corner, icon, title, sub] = st.metrics;
    format!(
        "gd2-appearance-v2 {} {} {opacity} {corner} {icon} {title} {sub}",
        u8::from(st.grouped),
        st.tint
    )
}
pub(crate) fn decode(s: &str) -> Option<Style> {
    let mut parts = s.split_whitespace();
    let legacy = match parts.next()? {
        "gd2-appearance-v1" => true,
        "gd2-appearance-v2" => false,
        _ => return None,
    };
    let grouped = match parts.next()? {
        "1" => true,
        "0" => false,
        _ => return None,
    };
    let tint = parts.next()?.parse::<usize>().ok()?;
    if tint >= TINTS.len() {
        return None;
    }
    let mut metrics = Style::default().metrics;
    for m in METRICS {
        if legacy && m == Metric::Subtitle {
            continue;
        }
        let n = parts.next()?.parse::<u8>().ok()?;
        let (lo, hi) = m.range();
        if !(lo..=hi).contains(&n) {
            return None;
        }
        metrics[m as usize] = n;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(Style {
        grouped,
        tint,
        metrics,
    })
}
pub fn load() -> Style {
    style_path()
        .ok()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|data| decode(&data))
        .unwrap_or_default()
}
fn save_to(path: &Path, style: &Style) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    {
        use std::io::Write;
        file.write_all(encode(style).as_bytes())?;
        file.sync_all()?;
    }
    drop(file);
    fs::rename(tmp, path)
}
pub(crate) fn save(st: &Style) -> io::Result<()> {
    save_to(&style_path()?, st)
}

fn menu_item(action: Action) -> bool {
    matches!(action, Action::Count(_) | Action::Position)
}
pub fn hit(s: &State, hits: &Hits, pt: (f32, f32)) -> Option<(Action, Rect)> {
    hits.iter()
        .rev()
        .copied()
        .find(|(a, b)| (!s.menu || menu_item(*a) || *a == Action::Menu) && b.has(pt))
}
pub fn down(s: &mut State, hits: &Hits, pt: (f32, f32)) {
    if let Some(m) = s.manager.as_mut() {
        m.blur_search();
    }
    s.focus = None;
    let Some((action, area)) = hit(s, hits, pt) else {
        s.menu = false;
        s.selected = None;
        return;
    };
    match action {
        Action::Apps(crate::desktop::manager::Cmd::Toggle(i)) => {
            s.drag = Some(Drag::Member(i, area, pt, pt, false));
        }
        Action::Apps(crate::desktop::manager::Cmd::Scroll) => {
            if let Some(m) = s.manager.as_mut() {
                let grab = m.grab(area, pt.1, s.height);
                s.drag = Some(Drag::AppScroll(area, grab));
            }
        }
        Action::Slider(m) => {
            s.set_slide(m, area, pt.0);
            s.drag = Some(Drag::Slider(m, area));
        }
        Action::Move => {
            s.drag = Some(Drag::Pane(pt.0 - area.x, pt.1 - area.y));
        }
        other => activate(s, other),
    }
}
pub fn activate(s: &mut State, action: Action) {
    if action != Action::Menu {
        s.menu = false;
    }
    match action {
        Action::Apps(cmd) => crate::desktop::manager::handle(s, cmd),
        Action::Board(cmd) => crate::board::act(s, cmd),
        Action::Tab(i) => {
            s.page = PAGES[i];
            s.source = 0;
            s.selected = None;
        }
        Action::Source(i) => {
            s.source = i;
            s.selected = None;
        }
        Action::Select(i) => s.selected = if s.selected == Some(i) { None } else { Some(i) },
        Action::Mode(grouped) => {
            s.style.grouped = grouped;
            s.saved = None;
        }
        Action::Tint(i) => {
            s.style.tint = i;
            s.saved = None;
        }
        Action::Mood(i) => {
            s.mood = i;
        }
        Action::Position | Action::Move => {
            s.position = (0.5, 0.5);
        }
        Action::Count(n) => {
            s.count = n;
            s.selected = None;
        }
        Action::Menu => s.menu = !s.menu,
        Action::Reset => {
            s.style = Style::default();
            s.saved = None;
        }
        Action::Save if s.manager.is_some() => {
            crate::desktop::manager::handle(s, crate::desktop::manager::Cmd::Apply)
        }
        Action::Save => {
            let result = save(&s.style)
                .map_err(|e| e.to_string())
                .and_then(|_| crate::desktop::apply().map_err(|e| e.to_string()));
            s.saved = Some(result.is_ok());
            if let Err(msg) = result {
                crate::desktop::notify_error(&msg);
            }
        }
        Action::Slider(_) => {}
    }
    if menu_item(action) {
        s.focus = None;
    }
}
pub fn drag(s: &mut State, pt: (f32, f32), canvas: Rect, release: bool) {
    match s.drag {
        Some(Drag::Member(i, b, start, _, moved)) => {
            let moved = moved || (pt.0 - start.0).abs().max((pt.1 - start.1).abs()) >= 5.;
            if release {
                if moved {
                    if let Some(m) = s.manager.as_mut()
                        && m.drop_at(i, pt, s.height, canvas.right() + crate::layout::SIDE)
                    {
                        s.saved = None;
                    }
                } else if b.has(pt) {
                    activate(s, Action::Apps(crate::desktop::manager::Cmd::Toggle(i)));
                }
            } else {
                s.drag = Some(Drag::Member(i, b, start, pt, moved));
            }
        }
        Some(Drag::AppScroll(track, grab)) => {
            if let Some(m) = s.manager.as_mut() {
                m.seek(track, pt.1, grab, s.height);
            }
        }
        Some(Drag::Slider(m, track)) => s.set_slide(m, track, pt.0),
        Some(Drag::Pane(dx, dy)) => s.reposition(pt.0 - dx, pt.1 - dy, canvas, release),
        None => {}
    }
    if release {
        s.drag = None;
    }
}
pub fn step(s: &mut State, m: Metric, delta: i32) {
    s.style.set(m, i32::from(s.style.get(m)) + delta);
    s.saved = None;
}
pub fn next_focus(s: &mut State, hits: &Hits, back: bool) {
    let list: Vec<Action> = hits
        .iter()
        .map(|(action, _)| *action)
        .filter(|a| {
            if s.menu {
                menu_item(*a)
            } else {
                !menu_item(*a)
                    && *a != Action::Move
                    && *a != Action::Apps(crate::desktop::manager::Cmd::Scroll)
            }
        })
        .collect();
    if list.is_empty() {
        return;
    }
    let n = list.len();
    let index = match list.iter().position(|i| Some(*i) == s.focus) {
        Some(i) => {
            if back {
                (i + n - 1) % n
            } else {
                (i + 1) % n
            }
        }
        None => {
            if back {
                n - 1
            } else {
                0
            }
        }
    };
    s.focus = Some(list[index]);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_roundtrip() {
        let s = Style {
            grouped: false,
            tint: 5,
            metrics: [70, 6, 32, 14, 16],
        };
        assert_eq!(decode(&encode(&s)), Some(s));
        let v = decode("gd2-appearance-v1 1 0 25 9 33 13").unwrap();
        assert_eq!(v.metrics, [25, 9, 33, 13, 14]);
        assert_eq!(decode(&encode(&v)).unwrap(), v);
        for bad in [
            "gd2-appearance-v2 1 0 25 9 33 13",
            "gd2-appearance-v2 1 0 25 9 33 13 19",
            "",
            "version 1",
            "gd2-appearance-v1 1 8 60 10 32 12",
            "gd2-appearance-v1 0 0 2 10 32 12",
            "gd2-appearance-v1 1 2 65 5 42 14",
        ] {
            assert_eq!(decode(bad), None);
        }
    }
    #[test]
    fn menu_and_drag() {
        let mut s = State::default();
        let stage = stage(WIDTH, HEIGHT);
        let bounds = Card::new(&s, stage).title;
        let hits = vec![
            (Action::Move, bounds),
            (Action::Menu, bounds.shift(302., 0.)),
        ];
        down(&mut s, &hits, (bounds.x + 315., bounds.y + 8.));
        assert!(s.menu && s.drag.is_none());
        down(&mut s, &hits, (5., 5.));
        assert!(!s.menu);
        down(&mut s, &hits, (bounds.x + 27., bounds.y + 8.));
        drag(&mut s, (20., 50.), stage, true);
        assert_eq!(s.position, (0., 0.));
        activate(&mut s, Action::Position);
        assert_eq!(s.position, (0.5, 0.5));
    }
}
