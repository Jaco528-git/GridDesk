//! Compact vector specimens at a 44-unit design size. These never launch an app.
use crate::graphics::Painter;
use crate::layout::{Page, Rect, r};
const WHITE: u32 = 0xffffff;
pub fn item(g: &Painter, b: Rect, page: Page, id: usize) {
    g.start_icon(b);
    match page {
        Page::Media => media(g, id),
        Page::Folders => folder(g),
        Page::Docs => download(g, id % 4),
        Page::Packages => download(g, id + 4),
    }
    g.end_icon();
}
fn media(g: &Painter, id: usize) {
    let tile = r(1., 1., 42., 42.);
    match id {
        0 => {
            g.shade(tile, 9., 0xff86b2, 0xf45a91, 1.);
            g.stroke(r(7., 14., 30., 21.), 5., WHITE, 1., 2.65);
            for pts in [
                [(14., 8.), (19., 14.)],
                [(30., 8.), (25., 14.)],
                [(15., 21.), (15., 25.)],
                [(29., 21.), (29., 25.)],
            ] {
                g.polyline(&pts, WHITE, 2.5)
            }
            g.polyline(
                &[(19., 28.), (21., 29.4), (23., 29.4), (25., 28.)],
                WHITE,
                2.,
            );
        }
        1 => {
            g.shade(r(1., 7., 42., 30.), 8., 0xff2935, 0xee0012, 1.);
            g.polygon(&[(18., 15.), (31., 22.), (18., 29.)], WHITE, 1.);
        }
        2 => {
            g.fill(tile, 9., 0x11151a, 1.);
            for (dx, dy, col) in [
                (-1.35, -1.1, 0x00e5f2),
                (1.35, 1.1, 0xff2359),
                (0., 0., WHITE),
            ] {
                let arc = (0..=24)
                    .map(|i| {
                        let angle = -1.4 - (i as f32) * 4.89 / 24.;
                        (17. + dx + 7. * angle.cos(), 28. + dy + 7. * angle.sin())
                    })
                    .collect::<Vec<_>>();
                g.polyline(&arc, col, 5.);
                g.polyline(
                    &[
                        (24. + dx, 28. + dy),
                        (24. + dx, 9. + dy),
                        (25.2 + dx, 12.4 + dy),
                        (28. + dx, 15.8 + dy),
                        (31. + dx, 17. + dy),
                        (34. + dx, 17.4 + dy),
                    ],
                    col,
                    5.,
                );
            }
        }
        3 => {
            g.shade(tile, 9., 0xffd130, 0xffb006, 1.);
            g.ring(22., 22., 15., WHITE, 2.5);
            g.polygon(&[(18., 14.), (31., 22.), (18., 30.)], WHITE, 1.);
        }
        4 => {
            g.shade(tile, 9., 0xff444c, 0xe91423, 1.);
            g.polyline(
                &[
                    (29., 7.),
                    (25.3, 8.),
                    (23.2, 10.4),
                    (22.1, 13.),
                    (22.7, 17.),
                    (24.1, 21.),
                    (24., 24.2),
                    (22., 27.),
                    (19., 28.),
                    (16.6, 27.),
                    (15.5, 24.4),
                    (16., 21.3),
                    (18.6, 18.),
                    (22., 16.6),
                    (26., 16.),
                    (29., 17.),
                    (32., 20.),
                    (33.2, 24.),
                    (32.2, 29.),
                    (29., 33.),
                    (24., 35.7),
                    (19., 36.),
                    (13.8, 34.),
                    (10., 30.),
                    (8., 25.),
                    (8., 21.),
                    (10., 16.),
                    (13.7, 12.6),
                ],
                WHITE,
                3.1,
            );
        }
        5 => {
            g.shade(tile, 9., 0xffea42, 0xffd321, 1.);
            g.disk(20., 24., 13., 0x09bb79, 1.);
            g.polygon(
                &[(19., 29.), (25., 8.), (34., 17.), (28., 16.), (24., 30.)],
                WHITE,
                1.,
            );
            g.disk(19., 28., 4.8, WHITE, 1.);
        }
        6 => {
            g.disk(22., 22., 21., 0x1bd765, 1.);
            for j in 0..3 {
                let t = j as f32;
                let curve: Vec<_> = (0..=12)
                    .map(|i| {
                        let u = i as f32 / 12.;
                        (
                            9. + 2. * t + u * (27. - 4. * t),
                            16. + 6.4 * t - 10. * u * (1. - u) + 2.1 * u,
                        )
                    })
                    .collect();
                g.polyline(&curve, 0x132b26, 3.8 - 0.45 * t);
            }
        }
        _ => {
            g.shade(tile, 9., 0xff7c55, 0xf03358, 1.);
            g.polygon(
                &[
                    (12., 9.),
                    (17., 9.),
                    (17., 20.),
                    (28., 9.),
                    (35., 9.),
                    (22., 22.),
                    (35., 35.),
                    (27., 35.),
                    (17., 24.),
                    (17., 35.),
                    (12., 35.),
                ],
                WHITE,
                1.,
            );
            g.disk(32., 22., 3., 0xffed89, 1.);
        }
    }
}
fn folder(g: &Painter) {
    g.fill(r(2., 7., 19., 13.), 3.5, 0xffbd27, 1.);
    g.fill(r(2., 10., 40., 26.), 3., 0xfbb32b, 1.);
    g.fill(r(5., 13., 34., 14.), 2., 0xfff6cc, 1.);
    g.shade(r(2., 15., 40., 22.), 3.5, 0xffe690, 0xffc740, 1.);
    g.stroke(r(2., 15., 40., 22.), 3.5, 0xbf7e13, 0.32, 0.7);
}
fn download(g: &Painter, id: usize) {
    if id >= 4 {
        g.shade(r(1., 1., 42., 42.), 9., 0x5ec2fc, 0x265aca, 1.);
        g.polygon(
            &[
                (7., 18.),
                (22., 25.),
                (37., 18.),
                (37., 32.),
                (22., 39.),
                (7., 32.),
            ],
            0xe3f4ff,
            1.,
        );
        g.line(22., 25., 22., 39., 0x3475cf, 1.5);
        g.polyline(&[(22., 5.), (22., 19.)], WHITE, 3.3);
        g.polyline(&[(16., 13.), (22., 19.), (28., 13.)], WHITE, 3.3);
        g.polyline(&[(8., 15.), (14., 12.)], WHITE, 2.);
        g.polyline(&[(30., 12.), (36., 15.)], WHITE, 2.);
    } else {
        let color = [0x2479d6, 0x12945b, 0xe7443c, 0xe97524][id];
        g.shadow(r(9., 4., 27., 36.), 2., 0.16);
        g.fill(r(8., 3., 28., 38.), 2., WHITE, 1.);
        g.polygon(&[(27., 3.), (36., 12.), (27., 12.)], 0xbbcce2, 1.);
        for y in [16., 21., 26., 31.] {
            g.fill(r(12., y, 20., 1.6), 0.6, 0xa9b7cc, 0.7);
        }
        g.fill(r(2., 18., 22., 18.), 2., color, 1.);
        g.text(
            ["W", "X", "PDF", "P"][id],
            r(2., 17., 22., 19.),
            if id == 2 { 8.5 } else { 12. },
            WHITE,
            true,
            true,
        );
    }
}
pub fn heading(g: &Painter, b: Rect, page: Page, c: u32) {
    g.start_icon(b);
    match page {
        Page::Media => {
            g.stroke(r(4., 7., 36., 30.), 5., c, 1., 3.);
            g.polygon(&[(18., 14.), (30., 22.), (18., 30.)], c, 1.);
        }
        Page::Folders => g.polyline(
            &[
                (4., 12.),
                (4., 9.),
                (16., 9.),
                (20., 13.),
                (40., 13.),
                (40., 36.),
                (4., 36.),
                (4., 12.),
            ],
            c,
            3.,
        ),
        Page::Docs => {
            g.polyline(
                &[
                    (8., 4.),
                    (26., 4.),
                    (36., 14.),
                    (36., 40.),
                    (8., 40.),
                    (8., 4.),
                ],
                c,
                3.,
            );
            g.polyline(&[(25., 5.), (25., 15.), (36., 15.)], c, 2.5);
            for y in [22., 29.] {
                g.line(14., y, 30., y, c, 2.4);
            }
        }
        Page::Packages => {
            g.polyline(&[(22., 5.), (22., 27.)], c, 3.5);
            g.polyline(&[(13., 18.), (22., 27.), (31., 18.)], c, 3.5);
            g.polyline(&[(5., 27.), (5., 36.), (39., 36.), (39., 27.)], c, 3.5);
        }
    }
    g.end_icon();
}
pub fn file(p: &Painter, b: Rect, kind: griddesk_preview::Kind, name: &str, custom: bool) {
    use griddesk_preview::{Kind::*, ext};
    p.start_icon(b);
    let suffix = ext(name);
    if custom {
        p.shade(r(2., 5., 40., 34.), 7., 0x7b95ff, 0x6364cd, 1.);
        for i in 0..2 {
            for j in 0..2 {
                p.fill(
                    r(10. + i as f32 * 13., 11. + j as f32 * 12., 10., 9.),
                    1.8,
                    WHITE,
                    0.96,
                );
            }
        }
    } else {
        match kind {
            Folder => folder(p),
            Package => download(p, 4),
            Document
                if matches!(
                    suffix.as_str(),
                    "xlsx" | "xls" | "csv" | "xlsm" | "et" | "ods" | "tsv"
                ) =>
            {
                download(p, 1)
            }
            Document if suffix == "pdf" => download(p, 2),
            Document if matches!(suffix.as_str(), "ppt" | "pptx" | "pptm" | "dps" | "odp") => {
                download(p, 3)
            }
            Document if matches!(suffix.as_str(), "doc" | "docx" | "docm" | "wps" | "odt") => {
                download(p, 0)
            }
            Image => {
                p.shade(r(2., 4., 40., 36.), 7., 0x69cdda, 0x238ba4, 1.);
                p.disk(13., 14., 4., 0xffe4a6, 1.);
                p.polygon(
                    &[
                        (6., 32.),
                        (15., 22.),
                        (20., 26.),
                        (29., 16.),
                        (38., 26.),
                        (38., 34.),
                        (6., 34.),
                    ],
                    WHITE,
                    0.96,
                );
            }
            Video => {
                p.shade(r(2., 6., 40., 32.), 7., 0x9a92fa, 0x6c58dc, 1.);
                p.polygon(&[(17., 13.), (31., 22.), (17., 31.)], WHITE, 1.);
            }
            Audio => {
                p.shade(r(2., 2., 40., 40.), 8., 0xff8d9c, 0xd64369, 1.);
                p.polyline(&[(15., 29.), (15., 14.), (31., 10.), (31., 25.)], WHITE, 3.);
                p.line(15., 17., 31., 13., WHITE, 3.);
                p.disk(11.5, 30., 4.8, WHITE, 1.);
                p.disk(27.5, 26., 4.8, WHITE, 1.);
            }
            Archive => {
                p.shade(r(4., 2., 36., 40.), 7., 0xb58ae6, 0x834dbe, 1.);
                for j in 0..6 {
                    p.fill(
                        r(18. + (j % 2) as f32 * 4., 4. + j as f32 * 3.7, 4., 3.7),
                        0.,
                        WHITE,
                        1.,
                    );
                }
                p.stroke(r(17., 27., 10., 9.), 2.5, WHITE, 1., 2.5);
            }
            Shortcut => {
                p.shade(r(3., 3., 38., 38.), 8., 0x7da5e4, 0x4975b5, 1.);
                p.polyline(&[(10., 31.), (31., 10.), (17., 10.)], WHITE, 3.);
                p.line(31., 10., 31., 25., WHITE, 3.);
            }
            _ => {
                let c = if kind == Document { 0x2a73cb } else { 0x657792 };
                p.shadow(r(8., 4., 28., 36.), 3., 0.15);
                p.fill(r(7., 3., 30., 38.), 3., WHITE, 1.);
                p.polygon(&[(26., 3.), (37., 14.), (26., 14.)], 0xbdd2e9, 1.);
                if suffix.is_empty() {
                    for i in 0..3 {
                        p.fill(r(12., 19. + i as f32 * 6., 20., 2.5), 1., c, 1.);
                    }
                } else {
                    let abbr = suffix
                        .chars()
                        .take(4)
                        .collect::<String>()
                        .to_ascii_uppercase();
                    p.fill(r(3., 19., 34., 16.), 3., c, 1.);
                    p.text(
                        &abbr,
                        r(3., 18., 34., 17.),
                        if abbr.len() > 3 { 8.5 } else { 10. },
                        WHITE,
                        true,
                        true,
                    );
                }
            }
        }
    }
    p.end_icon();
}
