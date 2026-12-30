//! Generated wallpaper samples. No screen or personal wallpaper is captured.
//! Each background and its soft-focus texture are built once per wallpaper.
pub const DIMENSIONS: (u32, u32) = (1184, 952);
type Rgb = [f32; 3];
pub const PALETTES: [[u32; 9]; 3] = [
    [
        0x6799c6, 0xffd5b2, 0xf6b494, 0xf0c4a6, 0x466b89, 0x344969, 0x182f47, 0x142f46, 0xfff3c9,
    ],
    [
        0x6ea8ac, 0xe5efe7, 0xbcdcd3, 0xc7e3d9, 0x417787, 0x276071, 0x124351, 0x052e43, 0xfff6d9,
    ],
    [
        0x2d345e, 0xe1b2c2, 0xb189af, 0x9499c1, 0x444971, 0x303a66, 0x172240, 0x101935, 0xffe9cc,
    ],
];
fn rgb(hex: u32) -> Rgb {
    [
        ((hex >> 16) & 255) as f32,
        ((hex >> 8) & 255) as f32,
        (hex & 255) as f32,
    ]
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0., 1.);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
fn hash(x: u32, y: u32) -> f32 {
    let mut n = x.wrapping_mul(0x8da6b343) ^ y.wrapping_mul(0xd8163841);
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    (n ^ (n >> 16)) as f32 / (u32::MAX as f32)
}
fn noise(x: f32, seed: u32) -> f32 {
    let i = x.floor() as i32;
    let f = x - x.floor();
    let a = hash(i as u32, seed);
    a + (hash((i + 1) as u32, seed) - a) * f * f * (3. - 2. * f)
}
fn ridge(x: f32, seed: u32) -> f32 {
    noise(x, seed) * 0.49
        + noise(x * 2.5, seed + 2) * 0.29
        + noise(x * 6., seed + 3) * 0.12
        + noise(x * 16., seed + 4) * 0.065
        + noise(x * 45., seed + 5) * 0.035
}
fn put(raw: &mut [u8], c: Rgb, grain: f32) {
    raw[0] = (c[2] + grain) as u8;
    raw[1] = (c[1] + grain) as u8;
    raw[2] = (c[0] + grain) as u8;
    raw[3] = 255;
}
pub fn landscape(mood: usize) -> (Vec<u8>, Vec<u8>) {
    let (w, h) = DIMENSIONS;
    let (w, h) = (w as usize, h as usize);
    let c = PALETTES[mood].map(rgb);
    let mut img = vec![0u8; w * h * 4];
    let sunx = if mood == 1 { 0.20 } else { 0.826 };
    let suny = if mood == 2 { 0.235 } else { 0.338 };
    let horizon = 0.595;
    let mut mountains = vec![[0.; 7]; w];
    for (i, e) in mountains.iter_mut().enumerate() {
        let x = i as f32 / w as f32;
        for (k, level) in e.iter_mut().enumerate() {
            let t = k as f32;
            let n = ridge(x * (4.8 + t * 0.4), 73 + k as u32 * 11 + mood as u32 * 7);
            let side = if k % 2 == 0 { x } else { 1. - x };
            let height = 0.104 * (1. - side).powi(3) + 0.145 * n;
            *level = 0.515 + t * 0.046 - height + if k > 3 { 0.15 * side } else { 0. };
            if k >= 4 {
                *level -= hash(i as u32, k as u32) * 0.007
            }
        }
    }
    for j in 0..h {
        let y = j as f32 / h as f32;
        let water = (y - horizon).max(0.);
        let haze = (y / horizon).max(0.).powf(1.17);
        let wave = hash(j as u32, 233);
        let cloud =
            noise(y * 64., 109) * 0.45 + noise(y * 132., 115) * 0.35 + noise(y * 256., 214) * 0.20;
        for (i, peaks) in mountains.iter().enumerate() {
            let x = i as f32 / w as f32;
            let g = hash(i as u32, j as u32);
            let dx = (x - sunx) * w as f32 / h as f32;
            let mut col;
            if y < horizon {
                let rad = (dx * dx + (y - suny) * (y - suny)).sqrt();
                col = mix(c[0], c[1], haze);
                col = mix(col, c[2], (0.7 - (rad * 1.7)).max(0.) * 0.65);
                col = mix(col, c[8], (1. - rad * 2.45).max(0.).powi(3) * 0.92);
                let whisper = noise(x * 3.0 + y * 9., 46);
                col = mix(col, c[8], (cloud + whisper - 1.0).max(0.) * 0.23);
                if mood == 2 && g > 0.99975 && y < 0.32 {
                    col = mix(col, c[8], 0.68)
                }
                col = mix(col, c[8], (0.029 - rad) * h as f32);
            } else {
                let f = water / (1. - horizon);
                let shimmer = noise(x * 38. + y * 6., j as u32 / 2);
                col = mix(c[3], c[4], (f * 2.3).min(1.));
                col = mix(col, c[6], f * f * 0.83);
                col = mix(col, c[8], (1. - dx.abs() * 3.3).max(0.) * (1. - f) * 0.5);
                let width = (0.08 + water * 0.5) * (wave * 0.7 + 0.4);
                let ripple =
                    ((1. - dx.abs() / width) * 1.25 + shimmer * 1.1 + wave * 0.6 - 1.79).max(0.);
                col = mix(col, c[8], ripple * (1. - f) * 1.85);
                col = mix(
                    col,
                    c[8],
                    (wave + shimmer - 1.0).max(0.) * (0.07 + f * 0.14),
                );
            }
            for (k, &alt) in peaks.iter().enumerate() {
                let t = k as f32;
                let side = if k % 2 == 0 { x } else { 1. - x };
                let base = horizon + 0.003 * t * t - (side * 0.19 * t * 0.12).powi(2);
                let sea = base - y;
                let over = y - alt;
                if sea >= 0. && over > 0. {
                    let land = mix(c[4], c[7], t / 6.);
                    let sky = mix(c[1], c[2], x);
                    let dist = ((6. - t) / 6.).powi(2) * 0.68;
                    col = mix(land, sky, dist + over * 0.56 + (g - 0.5) * 0.025);
                    col = mix(col, c[8], (1. - dx.abs() * 2.).max(0.) * dist * 0.36);
                    if sea < 0.0012 && k > 3 {
                        col = mix(col, c[3], 0.3)
                    }
                } else if y > horizon
                    && alt < base
                    && sea < 0.
                    && -sea < (base - alt) * (0.55 + wave * 0.35)
                {
                    col = mix(col, c[5], 0.12 + t * 0.035);
                }
            }
            // A pair of near silhouettes frames the water but leaves the horizon clean.
            let near =
                0.82 + 0.145 * (1. - (2. * x - 1.).abs()) - peaks[4] * 0.082 + peaks[6] * 0.018;
            if y > near + 0.045 * (x * 11.).sin() {
                col = mix(c[6], c[4], 0.12 + 0.04 * g + (y - near) * 0.3);
            }
            if y > 0.91 + 0.065 * (x * 5. + 4.).sin() - 0.016 * (x * 23.).cos() {
                col = c[7];
            }
            let u = (j * w + i) * 4;
            put(&mut img[u..u + 4], col, (g - 0.5) * 2.35);
        }
    }
    let mut soft = img.clone();
    let mut tmp = vec![0u8; img.len()];
    for radius in [17, 18, 20] {
        box_blur(&soft, &mut tmp, w, h, radius);
        box_blur(&tmp, &mut soft, h, w, radius);
    }
    (img, soft)
}
// Running sums with transposed output allow both axes to read contiguous pixels.
fn box_blur(src: &[u8], out: &mut [u8], w: usize, h: usize, radius: usize) {
    for y in 0..h {
        let row = &src[y * w * 4..(y + 1) * w * 4];
        let mut acc = [0i32; 3];
        for i in 0..radius * 2 + 1 {
            let k = i.saturating_sub(radius) * 4;
            for c in 0..3 {
                acc[c] += row[k + c] as i32;
            }
        }
        for x in 0..w {
            let k = (x * h + y) * 4;
            let lo = x.saturating_sub(radius) * 4;
            let hi = (x + radius + 1).min(w - 1) * 4;
            for c in 0..3 {
                out[k + c] = (acc[c] / (radius * 2 + 1) as i32) as u8;
                acc[c] += row[hi + c] as i32 - row[lo + c] as i32;
            }
            out[k + 3] = 255;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blur_preserves_solid_color() {
        let x = [30, 52, 140, 255].repeat(120);
        let mut y = vec![0; 480];
        box_blur(&x, &mut y, 15, 8, 3);
        assert_eq!(x, y);
    }
}
