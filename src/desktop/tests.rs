//! Geometry and scene isolation tests use no real application or personal filenames.
use super::{
    data::*,
    layout::*,
    screens::{Monitor, Screens},
};
use crate::layout::{Style, r};
#[test]
fn full_game_collection_keeps_weather_top_right_and_all_items_visible() {
    use super::paint::{Part, hit};
    let s = Screens {
        list: vec![monitor(1920., 1032., 0), monitor(800., 1232., -1600)],
        reserved: vec![],
    };
    let mut games = group("游戏", 31, false);
    for e in &mut games.items {
        e.sub.clear();
    }
    let groups = vec![
        group(BAR, 0, false),
        games,
        group("游戏插件", 11, false),
        group("游戏平台", 6, false),
    ];
    let mut p = Prefs {
        scene: 1,
        ..Default::default()
    };
    p.view_mut().pins.insert(
        s.key("游戏"),
        Pin {
            x: 1.,
            y: 0.12,
            secondary: false,
            locked: false,
        },
    );
    let a = plan(&groups, &p, &Library::default(), &Style::default(), &s).unwrap();
    let (bar, place) = &a[0];
    assert!(place.b.right() > 1880. && place.b.y < 50.);
    assert_eq!(hit(bar, &groups[0], (12., 24.), 0.), Part::Heading);
    assert_eq!(hit(bar, &groups[0], (bar.w * 0.72, 24.), 0.), Part::Scene);
    assert_eq!(hit(bar, &groups[0], (bar.w - 18., 24.), 0.), Part::Menu);
    assert_eq!(a[1].0.slots.len(), 31);
    assert!(!a[1].0.scrolling());
}
#[test]
fn small_titles_always_leave_a_full_row() {
    use crate::layout::Metric;
    let mut st = Style::default();
    let initial = st.get(Metric::Title);
    for v in 11..=18 {
        st.set(Metric::Subtitle, v);
        let t = design(&group("影音娱乐", 8, false), &st, &Prefs::default(), 0);
        assert_eq!(st.get(Metric::Title), initial);
        for (_, area) in &t.sections {
            let label = r(area.x, area.y, area.w, st.subtitle_height());
            assert!(t.slots.iter().all(|tile| !overlap(label, tile.b)));
        }
    }
}
fn monitor(w: f32, h: f32, x: i32) -> Monitor {
    Monitor {
        x,
        y: 0,
        w,
        h,
        scale: 2.,
        primary: x == 0,
    }
}
fn group(name: &str, n: usize, files: bool) -> Group {
    let items = (0..n)
        .map(|i| Item {
            id: format!("demo-{i}"),
            title: format!("样例 {i}"),
            kind: None,
            path: String::new(),
            source: None,
            sub: if i < 4 {
                "视频".into()
            } else if i < 8 {
                "音乐与音频".into()
            } else {
                format!("other-{i}")
            },
        })
        .collect();
    Group {
        name: name.into(),
        items,
        files,
    }
}
fn fixture() -> Vec<Group> {
    let mut groups = vec![group(BAR, 0, false)];
    for (i, n) in [7, 14, 1, 9, 3, 10, 6].into_iter().enumerate() {
        groups.push(group(APP_GROUPS[i], n, false));
    }
    for (i, n) in [19, 70, 23, 6, 28, 6, 5].into_iter().enumerate() {
        groups.push(group(FILE_GROUPS[i], n, true));
    }
    groups
}
fn verify(s: &Screens, dual: bool) {
    let g = fixture();
    let library = Library::default();
    let mut p = Prefs::default();
    let style = Style::default();
    let first = plan(&g, &p, &library, &style, s).unwrap();
    assert_eq!(first.len(), g.len());
    let mut taken = vec![];
    for (group, (layout, place)) in g.iter().zip(&first) {
        assert!(free(s, *place, &taken));
        taken.push(*place);
        if dual && group.files {
            assert_ne!(place.monitor, 0);
        }
        if !place.b.has((place.b.x + 1., place.b.y + 1.)) {
            panic!("bad bounds")
        }
        let mut order = layout.slots.iter().map(|t| t.i).collect::<Vec<_>>();
        order.sort();
        assert_eq!(order, (0..group.items.len()).collect::<Vec<_>>());
        for (k, a) in layout.slots.iter().enumerate() {
            assert!(a.b.x >= 0. && a.b.y >= layout.body && a.b.right() <= layout.w);
            assert!(a.b.bottom() <= layout.h + layout.max_scroll() + 0.1);
            for b in layout.slots.iter().skip(k + 1) {
                assert!(!overlap(a.b, b.b));
            }
        }
    }
    // Save one drag anchor and make sure its monitor survives reconstruction.
    let target = first[2].1;
    p.view_mut()
        .pins
        .insert(slot(&g[2].name, dual), target.pin(s));
    let again = plan(&g, &p, &library, &style, s).unwrap();
    assert_eq!(again[2].1, target);
}
#[test]
fn primary_and_portrait_with_widgets() {
    let screens = Screens {
        list: vec![monitor(1920., 1032., 0), monitor(800., 1232., -1600)],
        reserved: vec![
            (0, r(960., 52., 252., 394.)),
            (0, r(1228., 54., 256., 916.)),
        ],
    };
    verify(&screens, true);
    assert_eq!(screens.containing(-800, 340), 1);
    assert_eq!(screens.containing(800, 340), 0);
}
#[test]
fn single_portrait_falls_back_without_dropping_items() {
    verify(
        &Screens {
            list: vec![monitor(800., 1232., 0)],
            reserved: vec![],
        },
        false,
    );
}
#[test]
fn media_labels_never_split_a_singleton() {
    let style = Style::default();
    let p = Prefs::default();
    for n in 1..=12 {
        let g = group("影音娱乐", n, false);
        let l = design(&g, &style, &p, 0);
        assert_eq!(l.sections.len(), if n < 6 { 0 } else { 2 });
        if n >= 6 {
            assert_eq!(l.sections[0].0, "视频");
            assert_eq!(l.sections[1].0, "音乐");
        }
    }
}
#[test]
fn hit_test_tracks_scroll() {
    let l = design(
        &group("文档", 73, true),
        &Style::default(),
        &Prefs::default(),
        0,
    );
    let end = l.max_scroll();
    let last = l.slots.last().unwrap();
    assert!(end > 0.);
    assert_eq!(l.hit((last.b.cx(), last.b.cy() - end), end), Some(72));
    assert_eq!(l.hit((last.b.cx(), 10.), end), None);
}
#[test]
fn insufficient_space_fails_closed() {
    let map = Screens {
        list: vec![monitor(800., 1200., 0)],
        reserved: vec![(0, r(0., 0., 800., 1190.))],
    };
    assert!(
        plan(
            &fixture(),
            &Prefs::default(),
            &Library::default(),
            &Style::default(),
            &map
        )
        .is_err()
    );
}

#[test]
fn fixed_grid_rejects_free_pixel_placement_and_respects_both_monitors() {
    let desktop = Screens {
        list: vec![monitor(1920., 1032., 0), monitor(800., 1232., -1600)],
        reserved: vec![(0, r(700., 412., 260., 580.))],
    };
    let blocked = nearest(&desktop, 0, r(400., 300., 317.5, 176.), &[]).unwrap();
    let into_widget = nearest(&desktop, 0, blocked.b.shift(40., 0.), &[]).unwrap();
    assert_eq!(blocked, into_widget);
    let q = r(400., 100., 317.5, 176.);
    let mut last = nearest(&desktop, 0, q, &[]).unwrap();
    assert!(super::grid::contains(desktop.list[0], last.b));
    let small = nearest(&desktop, 0, last.b.shift(10., 11.), &[]).unwrap();
    assert_eq!(last, small);
    let step = nearest(&desktop, 0, last.b.shift(40., 0.), &[]).unwrap();
    assert_eq!(step.b.x - last.b.x, super::grid::DX);
    assert_eq!(step.b.w, last.b.w);
    let back = nearest(&desktop, 1, r(22., 77., q.w, q.h), &[]).unwrap();
    assert!(free(&desktop, back, &[]));
    assert_eq!(super::grid::label(last.b), super::grid::label(back.b));
    for m in [0, 1] {
        for dx in (-200..1700).step_by(43) {
            let to = nearest(&desktop, m, r(dx as f32, 100., q.w, q.h), &[last]).unwrap();
            assert_eq!((to.b.w, to.b.h), (q.w, q.h));
            assert!(free(&desktop, to, &[last]));
            last = to;
        }
    }
}
#[test]
fn switching_screen_sets_preserves_dual_pins_and_avoids_partial_rows() {
    let lib = Library::default();
    let mut p = Prefs::default();
    let st = Style::default();
    let both = Screens {
        list: vec![monitor(1920., 1032., 0), monitor(800., 1232., -1600)],
        reserved: vec![],
    };
    let portrait = Screens {
        list: vec![monitor(800., 1232., 0)],
        reserved: vec![],
    };
    let groups = fixture();
    let anchor = nearest(&both, 0, r(201., 100., 317.5, 176.), &[]).unwrap();
    p.view_mut()
        .pins
        .insert(both.key(&groups[1].name), anchor.pin(&both));
    let saved = p.clone();
    let positions = |m: &Screens| {
        plan(&groups, &p, &lib, &st, m)
            .unwrap()
            .into_iter()
            .map(|a| a.1)
            .collect::<Vec<_>>()
    };
    let first = positions(&both);
    assert_ne!(both.key("文档"), portrait.key("文档"));
    for m in [&portrait, &both] {
        let pack = plan(&groups, &p, &lib, &st, m).unwrap();
        let mut visible = 0;
        for (i, (l, pos)) in pack.iter().enumerate() {
            assert!(super::grid::contains(m.list[pos.monitor], pos.b));
            if l.sections.is_empty() {
                for tile in &l.slots {
                    assert!(tile.b.y >= l.h - 4. || tile.b.bottom() <= l.h - 3.);
                }
            }
            let count = l.slots.iter().filter(|v| v.b.bottom() <= l.h - 2.).count();
            if !groups[i].files {
                assert_eq!(count, groups[i].items.len());
            }
            visible += count;
        }
        assert!(visible >= 140);
        if m.list.len() == 2 {
            assert_eq!(visible, 207)
        }
    }
    assert_eq!(positions(&both), first);
    assert_eq!(saved, p);
}

#[test]
fn drag_icons_between_sections_and_out_then_restore_scene() {
    use super::{
        arrange::apply,
        paint::{Part, hit},
    };
    let mut p = Prefs::default();
    let mut g = group("游戏插件", 11, false);
    let style = Style::default();
    let l = design(&g, &style, &p, 0);
    let dest = l.sections[1].1;
    let header = (dest.cx(), dest.y + 6.);
    assert_eq!(hit(&l, &g, header, 0.), Part::Section(1));
    assert!(apply(p.view_mut(), &g, &l, 0., Part::Icon(8), header));
    p.view().arrange(&mut g);
    assert_eq!(g.items.last().unwrap().id, "demo-8");
    let l = design(&g, &style, &p, 0);
    let zone = l.sections[1].1;
    assert!(apply(
        p.view_mut(),
        &g,
        &l,
        0.,
        Part::Section(0),
        (zone.cx(), zone.cy())
    ));
    let p2: Prefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(p2.views[1], Prefs::default().views[1]);
    let mut fresh = group("游戏插件", 11, false);
    p2.view().arrange(&mut fresh);
    let l = design(&fresh, &style, &p2, 0);
    assert_eq!(l.sections[0].0, "音乐");
    assert_eq!(sections(&fresh, p2.view())[0].1.len(), 5);
    assert!(apply(
        p.view_mut(),
        &fresh,
        &l,
        0.,
        Part::Icon(10),
        (2., l.body + 4.)
    ));
    p.view().arrange(&mut fresh);
    assert_eq!(fresh.items.last().unwrap().sub, "");
}
#[test]
fn flat_drag_scroll_bounds_and_hidden_slots() {
    use super::{arrange::apply, paint::Part};
    let mut view: Choices = serde_json::from_str("{}").unwrap();
    let mut g = group("应用", 12, false);
    for item in &mut g.items {
        item.sub.clear();
    }
    let l = design(&g, &Style::default(), &Prefs::default(), 3);
    let b = l.slots.last().unwrap().b;
    let scroll = l.max_scroll();
    assert!(scroll > 0.);
    for pos in [(-1., 70.), (30., 0.), (l.w + 1., 70.), (12., l.h)] {
        assert!(!apply(&mut view, &g, &l, 0., Part::Icon(0), pos));
    }
    assert!(view.icon_order.is_empty());
    let at = (b.cx(), b.cy() - scroll);
    assert!(apply(&mut view, &g, &l, scroll, Part::Icon(0), at));
    view.arrange(&mut g);
    assert_eq!(g.items.last().unwrap().id, "demo-0");
    g.items.remove(1);
    let l = design(&g, &Style::default(), &Prefs::default(), 0);
    let b = l.slots[1].b;
    assert!(apply(
        &mut view,
        &g,
        &l,
        0.,
        Part::Icon(0),
        (b.cx(), b.cy())
    ));
    assert_eq!(view.icon_order["应用"][1], "demo-2");
    g.files = true;
    assert!(!apply(
        &mut view,
        &g,
        &l,
        0.,
        Part::Icon(0),
        (b.cx(), b.cy())
    ));
}

#[test]
fn plugin_drag_between_visible_tiles_preserves_both_groups() {
    use super::{arrange::apply, paint::Part};
    let mut p = Prefs::default();
    let mut g = group("游戏插件", 11, false);
    for (i, item) in g.items.iter_mut().enumerate() {
        item.sub = match i {
            0..=2 => "控制与显示",
            3..=4 => "模组管理",
            _ => "",
        }
        .into();
    }
    let l = design(&g, &Style::default(), &p, 0);
    let b = l.slots.iter().find(|v| v.i == 4).unwrap().b;
    assert!(apply(
        p.view_mut(),
        &g,
        &l,
        0.,
        Part::Icon(0),
        (b.cx(), b.cy())
    ));
    p.view().arrange(&mut g);
    let groups = sections(&g, p.view());
    assert_eq!(groups[0].0, "控制与显示");
    assert_eq!(groups[0].1.len(), 2);
    assert_eq!(groups[1].0, "模组管理");
    assert_eq!(
        groups[1]
            .1
            .iter()
            .map(|&i| g.items[i].id.as_str())
            .collect::<Vec<_>>(),
        ["demo-3", "demo-0", "demo-4"]
    );
    assert_eq!(groups[2].1.len(), 6);
}
