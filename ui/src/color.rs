//! Couleurs d'ambiance tirees de la pochette.

#[derive(Clone, Debug, PartialEq)]
pub struct Tint {
    pub accent: String,
    pub back: String,
    pub glow: String,
}

const BINS: usize = 24;

/// `pixels` : suite de rouge, vert, bleu, alpha.
pub fn tint(pixels: &[u8]) -> Option<Tint> {
    let mut weight = [0.0f64; BINS];
    let mut total = 0.0;
    let mut count = 0.0;
    for p in pixels.chunks_exact(4) {
        let (h, s, l) = hsl(p[0], p[1], p[2]);
        // Les couleurs vives et de clarte moyenne sont celles qu'on retient.
        let force = s * (1.0 - (2.0 * l - 1.0).abs());
        weight[(h / 360.0 * BINS as f64) as usize % BINS] += force;
        total += force;
        count += 1.0;
    }
    if count == 0.0 {
        return None;
    }
    // Pochette noir et blanc : ambiance neutre plutot qu'une teinte au hasard.
    if total / count < 0.04 {
        return Some(Tint { accent: hex(0.0, 0.0, 0.88), back: hex(200.0, 0.2, 0.025), glow: hex(200.0, 0.08, 0.3) });
    }
    let around = |i: usize| weight[i] + 0.6 * (weight[(i + 1) % BINS] + weight[(i + BINS - 1) % BINS]);
    let main = (0..BINS).max_by(|a, b| around(*a).total_cmp(&around(*b)))?;
    let far = |i: usize| {
        let d = i.abs_diff(main);
        d.min(BINS - d) >= 3
    };
    let second = (0..BINS)
        .filter(|i| far(*i) && around(*i) > around(main) * 0.25)
        .max_by(|a, b| around(*a).total_cmp(&around(*b)));
    let hue = |i: usize| (i as f64 + 0.5) * 360.0 / BINS as f64;
    let base = hue(main);
    let accent = second.map_or(base, hue);
    Some(Tint { accent: hex(accent, 0.5, 0.72), back: hex(base, 0.24, 0.026), glow: hex(base, 0.36, 0.3) })
}

fn hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let [r, g, b] = [r, g, b].map(|c| c as f64 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let l = (max + min) / 2.0;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn hex(h: f64, s: f64, l: f64) -> String {
    let channel = |n: f64| {
        let k = (n + h / 30.0) % 12.0;
        let v = l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (v * 255.0).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", channel(0.0), channel(8.0), channel(4.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions() {
        assert_eq!(hex(0.0, 1.0, 0.5), "#ff0000");
        assert_eq!(hex(120.0, 1.0, 0.5), "#00ff00");
        assert_eq!(hsl(0, 0, 255), (240.0, 1.0, 0.5));
    }

    #[test]
    fn dominante() {
        let mut pixels = [20, 40, 200, 255].repeat(80);
        pixels.extend([240, 140, 20, 255].repeat(40));
        let t = tint(&pixels).unwrap();
        let hue = |c: &str| {
            let v = |i| u8::from_str_radix(&c[i..i + 2], 16).unwrap();
            hsl(v(1), v(3), v(5)).0
        };
        assert!((200.0..265.0).contains(&hue(&t.back)), "{t:?}");
        assert!((20.0..50.0).contains(&hue(&t.accent)), "{t:?}");
    }

    #[test]
    fn noir_et_blanc() {
        assert_eq!(tint(&[128, 128, 128, 255].repeat(10)).unwrap().accent, "#e0e0e0");
        assert!(tint(&[]).is_none());
    }
}
