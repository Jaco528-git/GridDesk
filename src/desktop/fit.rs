//! Pack cards into the working area of each monitor. The ordinary floating
//! layout is preferred when it shows all items. When space is tight, try
//! successively smaller cells, reducing row count only as a last resort.
use super::grid::{self, DX, DY, GAP};
use super::{
    data::*,
    layout::{self, Layout, Place, Tile},
    screens::Screens,
};
use crate::layout::{Style, r};
type Arrangement = Vec<(Layout, Place)>;
#[derive(Clone, Copy, Debug)]
struct Step {
    cell: f32,
    files: f32,
    apps: f32,
}
const STEPS: [Step; 9] = [
    Step {
        cell: 80.,
        files: 82.,
        apps: 68.,
    },
    Step {
        cell: 72.,
        files: 75.,
        apps: 63.,
    },
    Step {
        cell: 66.,
        files: 69.,
        apps: 59.,
    },
    Step {
        cell: 60.,
        files: 65.,
        apps: 56.,
    },
    Step {
        cell: 56.,
        files: 61.,
        apps: 53.,
    },
    Step {
        cell: 53.,
        files: 59.,
        apps: 51.,
    },
    Step {
        cell: 52.,
        files: 57.,
        apps: 49.,
    },
    Step {
        cell: 51.,
        files: 55.,
        apps: 48.,
    },
    Step {
        cell: 50.,
        files: 53.,
        apps: 46.,
    },
];
#[derive(Clone, Copy)]
struct Lane {
    x: f32,
    y: f32,
    h: f32,
}

fn lanes(s: &Screens, id: usize, n: usize, width: f32) -> Vec<Lane> {
    let monitor = s.list[id];
    let mut out = vec![];
    for col in 0..n {
        let x = grid::start(monitor.w, DX) + (width + GAP) * col as f32;
        let mut obstacles: Vec<_> = s
            .reserved
            .iter()
            .filter(|(k, b)| *k == id && b.x - GAP < x + width && b.right() + GAP > x)
            .map(|(_, b)| b.pad(-GAP))
            .collect();
        obstacles.sort_by(|a, b| a.y.total_cmp(&b.y));
        let first = grid::start(monitor.h, DY);
        let mut top = first;
        for b in obstacles {
            let end = b.y.floor().min(monitor.h - first);
            if end - top >= 48. {
                out.push(Lane {
                    x,
                    y: top,
                    h: end - top,
                });
            }
            top = top.max(first + ((b.bottom() - first) / DY).ceil() * DY);
        }
        if monitor.h - top - first >= 48. {
            out.push(Lane {
                x,
                y: top,
                h: (monitor.h - first - top).floor(),
            });
        }
    }
    out
}

#[derive(Clone)]
struct Strip {
    start: usize,
    second: Option<usize>,
    height: f32,
    app: bool,
}
fn assignment(bands: &[Strip], lanes: &[Lane]) -> Option<Vec<usize>> {
    if lanes.is_empty() {
        return None;
    }
    let costs = bands
        .iter()
        .map(|v| (v.height + GAP).ceil() as usize)
        .collect::<Vec<_>>();
    let capacities = lanes
        .iter()
        .map(|v| (v.h + GAP).floor() as usize)
        .collect::<Vec<_>>();
    let sum = costs.iter().sum::<usize>();
    if sum > capacities.iter().sum::<usize>() {
        return None;
    }
    if lanes.len() == 1 {
        return Some(vec![0; bands.len()]);
    }
    if lanes.len() == 2 && bands.len() <= 60 {
        // Dynamic programming gives exact column heights, while preferring one
        // contiguous run of apps and the opposite column for the largest files.
        let mut states = vec![None; capacities[0] + 1];
        states[0] = Some((0usize, 0u64));
        for (i, &cost) in costs.iter().enumerate() {
            let mut next = vec![None; states.len()];
            for (j, state) in states.iter().enumerate() {
                let Some((penalty, bits)) = *state else {
                    continue;
                };
                for side in 0..=1 {
                    let x = j + if side == 0 { cost } else { 0 };
                    if x >= next.len() {
                        continue;
                    }
                    let p = penalty
                        + if bands[i].app && side == 1 {
                            120 + cost / 3
                        } else if !bands[i].app && side == 0 {
                            cost / 4
                        } else {
                            0
                        };
                    if next[x].is_none_or(|(best, _)| p < best) {
                        next[x] = Some((p, bits | ((side as u64) << i)));
                    }
                }
            }
            states = next;
        }
        let (_, bits) = states
            .iter()
            .enumerate()
            .filter_map(|(x, s)| {
                let (p, bits) = (*s)?;
                let y = sum - x;
                if y > capacities[1] {
                    return None;
                }
                Some((
                    p + (capacities[0] - x).abs_diff(capacities[1] - y) / 4,
                    bits,
                ))
            })
            .min_by_key(|v| v.0)?;
        return Some(
            (0..bands.len())
                .map(|i| ((bits >> i) & 1) as usize)
                .collect(),
        );
    }
    let mut free = capacities;
    let mut slots = vec![0; bands.len()];
    let mut order = (0..bands.len()).collect::<Vec<_>>();
    order.sort_by_key(|&i| std::cmp::Reverse(costs[i]));
    for i in order {
        let k = (0..lanes.len())
            .filter(|&j| free[j] >= costs[i])
            .max_by_key(|&j| free[j])?;
        free[k] -= costs[i];
        slots[i] = k;
    }
    Some(slots)
}
fn measure(
    g: &Group,
    prefs: &Prefs,
    style: &Style,
    w: f32,
    step: Step,
    limit: usize,
    grouped: bool,
) -> Layout {
    if g.control() {
        let mut bar = layout::design(g, style, prefs, 0);
        bar.w = w;
        return bar;
    }
    let mut l = Layout {
        w,
        h: 0.,
        body: 30.,
        slots: vec![],
        sections: vec![],
        content: 0.,
    };
    let override_rows = prefs.view().rows.get(&g.name).copied().map(usize::from);
    let n = g.items.len();
    let pitch = if g.files { step.files } else { step.apps };
    let cols = (((w - 12.) / step.cell).floor() as usize).clamp(2, 9);
    let parts = if grouped && prefs.view().grouped(&g.name, style.grouped) {
        layout::sections(g, prefs.view())
    } else {
        vec![]
    };
    if parts.is_empty() {
        let count = cols.min(n.max(1));
        let rows = n.div_ceil(count);
        let stride = ((w - 12.) / count as f32).min(step.cell * 1.37);
        let start = (w - stride * count as f32) * 0.5;
        for i in 0..n {
            l.slots.push(Tile {
                i,
                b: r(
                    start + (i % count) as f32 * stride,
                    l.body + (i / count) as f32 * pitch,
                    stride,
                    pitch,
                ),
            });
        }
        let cap = override_rows
            .unwrap_or(if g.files { limit } else { usize::MAX })
            .max(1);
        l.h = l.body + pitch * rows.min(cap) as f32 + 4.;
        l.content = l.body + pitch * rows as f32 + 4.;
    } else {
        let mut floor = [l.body, l.body];
        let width = (w - 18.) / 2.;
        let columns = (((width - 6.) / step.cell).floor() as usize).clamp(2, 4);
        for (title, items) in parts {
            let col = usize::from(floor[1] < floor[0]);
            let n = items.len();
            let count = columns.min(n.max(1));
            let header = if title.is_empty() {
                1.
            } else {
                style.subtitle_height()
            };
            let y = floor[col];
            let x = 6. + col as f32 * (width + 6.);
            let height = header + n.div_ceil(count) as f32 * pitch + 2.;
            if !title.is_empty() {
                l.sections.push((title, r(x, y, width, height)));
            }
            let stride = ((width - 4.) / count as f32).min(step.cell * 1.2);
            for (j, &i) in items.iter().enumerate() {
                l.slots.push(Tile {
                    i,
                    b: r(
                        x + (width - stride * count as f32) * 0.5 + (j % count) as f32 * stride,
                        y + header + (j / count) as f32 * pitch,
                        stride,
                        pitch,
                    ),
                });
            }
            floor[col] += height + 4.;
        }
        l.h = floor[0].max(floor[1]);
        l.content = l.h;
        if let Some(rows) = override_rows {
            l.h =
                l.h.min(l.body + rows as f32 * pitch + style.subtitle_height() + 6.);
        }
    }
    l
}
struct Bundle<'a> {
    all: &'a [Group],
    ids: &'a [usize],
    prefs: &'a Prefs,
    style: &'a Style,
    map: &'a Screens,
    screen: usize,
}
impl Bundle<'_> {
    fn fit(&self, count: usize, step: Step, limit: usize, grouped: bool) -> Option<Arrangement> {
        let s = self.map;
        let id = self.screen;
        let m = s.list[id];
        let width = (grid::capacity(m.w, DX) / count) as f32 * DX - GAP;
        if width < 274. {
            return None;
        }
        let mut space = lanes(s, id, count, width);
        let half = (grid::span(width, DX) / 2) as f32 * DX - GAP;
        let mut designs = Vec::new();
        let mut short: Option<usize> = None;
        let mut strips: Vec<Strip> = vec![];
        for (j, &i) in self.ids.iter().enumerate() {
            let g = &self.all[i];
            let small = half >= 168. && !g.files && !g.control() && g.items.len() <= 3;
            let ww = if small { half } else { width };
            let mut t = measure(g, self.prefs, self.style, ww, step, limit, grouped);
            grid::size(&mut t, Some(ww));
            let height = t.h;
            designs.push(t);
            if small {
                if let Some(k) = short.take() {
                    let prev: &mut Strip = &mut strips[k];
                    prev.second = Some(j);
                    prev.height = prev.height.max(height);
                    continue;
                }
                short = Some(strips.len());
            }
            strips.push(Strip {
                start: j,
                second: None,
                height,
                app: !g.files,
            });
        }
        let slot = assignment(&strips, &space)?;
        let mut positions = vec![None; designs.len()];
        for (st, k) in strips.iter().zip(slot) {
            let lane = &mut space[k];
            let x = lane.x;
            let y = lane.y;
            positions[st.start] = Some(Place {
                monitor: id,
                b: r(x, y, designs[st.start].w, designs[st.start].h),
            });
            if let Some(second) = st.second {
                positions[second] = Some(Place {
                    monitor: id,
                    b: r(x + half + GAP, y, half, designs[second].h),
                });
            }
            lane.y += st.height + GAP;
        }
        let mut out = designs
            .into_iter()
            .zip(positions)
            .map(|(t, p)| p.map(|place| (t, place)))
            .collect::<Option<Arrangement>>()?;
        // A saved pin only changes the order of this layout, never the saved
        // profile of a different monitor arrangement.
        let mut fixed = Vec::new();
        let mut rest = Vec::new();
        for (j, &i) in self.ids.iter().enumerate() {
            let key = format!("{}:{}", s.signature(), self.all[i].name);
            if let Some(pin) = self.prefs.view().pins.get(&key) {
                fixed.push((j, *pin));
            } else if self.all[i].control() && id == 0 {
                // Even when dense packing replaces the regular layout, retain the
                // upper-right weather strip unless the user explicitly moved it.
                fixed.push((
                    j,
                    Pin {
                        secondary: false,
                        x: 1.,
                        y: 0.,
                        locked: false,
                    },
                ));
            } else {
                rest.push(j);
            }
        }
        fixed.sort_by_key(|(j, pin)| (!pin.locked, !self.all[self.ids[*j]].control()));
        if !fixed.is_empty() {
            let mut taken = vec![];
            let mut tentative = out.clone();
            for (j, pin) in fixed {
                let b = out[j].1.b;
                let x = grid::EDGE + pin.x * (m.w - 2. * grid::EDGE - b.w);
                let y = grid::EDGE + pin.y * (m.h - 2. * grid::EDGE - b.h);
                let Some(want) = layout::nearest(s, id, r(x, y, b.w, b.h), &taken) else {
                    continue;
                };
                tentative[j].1 = want;
                taken.push(want);
            }
            let mut ok = true;
            for j in rest {
                let pos = tentative[j].1;
                let p = if layout::free(s, pos, &taken) {
                    Some(pos)
                } else {
                    layout::nearest(s, id, pos.b, &taken)
                };
                if let Some(p) = p {
                    tentative[j].1 = p;
                    taken.push(p)
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && taken.len() == out.len() {
                out = tentative
            }
        }
        let mut taken = vec![];
        for (_, p) in &out {
            if !layout::free(s, *p, &taken) {
                return None;
            }
            taken.push(*p);
        }
        Some(out)
    }
    fn best(&self) -> Option<Arrangement> {
        let w = self.map.list[self.screen].w;
        let mut counts = (1..=((w - 14.) / 284.).floor().min(8.) as usize).collect::<Vec<_>>();
        counts.sort_by_key(|&k| ((w / k as f32 - 390.).abs()) as i32);
        let total = self
            .ids
            .iter()
            .map(|&i| self.all[i].items.len())
            .sum::<usize>();
        let mut best = None;
        let mut score = 0;
        for limit in [usize::MAX, 12, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1] {
            for (index, &step) in STEPS.iter().enumerate() {
                for &count in &counts {
                    if count == 1 && w > 590. {
                        continue;
                    }
                    for grouped in [true, false] {
                        if let Some(panes) = self.fit(count, step, limit, grouped) {
                            let seen: usize = panes
                                .iter()
                                .map(|(l, _)| {
                                    l.slots.iter().filter(|v| v.b.bottom() <= l.h - 2.).count()
                                })
                                .sum();
                            if seen == total {
                                return Some(panes);
                            }
                            let rank =
                                seen * 256 + (STEPS.len() - index) * 8 + usize::from(grouped);
                            if rank > score {
                                best = Some(panes);
                                score = rank;
                            }
                        }
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        best
    }
}
pub fn improve(
    groups: &[Group],
    prefs: &Prefs,
    style: &Style,
    s: &Screens,
    base: Option<Arrangement>,
) -> Option<Arrangement> {
    let mut result = vec![None; groups.len()];
    for screen in 0..s.list.len() {
        let ids: Vec<usize> = groups
            .iter()
            .enumerate()
            .filter_map(|(i, g)| {
                let explicit = prefs
                    .view()
                    .pins
                    .contains_key(&slot(&g.name, s.list.len() > 1));
                let target = if g.files && !explicit && s.list.len() > 1 {
                    1
                } else {
                    base.as_ref()
                        .map_or(usize::from(g.files && s.list.len() > 1), |a| a[i].1.monitor)
                };
                (target == screen).then_some(i)
            })
            .collect();
        if ids.is_empty() {
            continue;
        }
        let regular = base
            .as_ref()
            .map(|a| ids.iter().map(|&i| a[i].clone()).collect::<Vec<_>>());
        let clipped = regular.as_ref().is_none_or(|a| {
            a.iter().enumerate().any(|(j, (l, p))| {
                p.monitor != screen
                    || l.scrolling() && !prefs.view().rows.contains_key(&groups[ids[j]].name)
            })
        });
        let better = if clipped {
            Bundle {
                all: groups,
                ids: &ids,
                prefs,
                style,
                map: s,
                screen,
            }
            .best()
        } else {
            None
        };
        let chosen = better.or(regular)?;
        if chosen.iter().any(|(_, p)| p.monitor != screen) {
            return base;
        }
        for (&i, pair) in ids.iter().zip(chosen) {
            result[i] = Some(pair)
        }
    }
    result.into_iter().collect()
}
