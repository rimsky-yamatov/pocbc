//! Software framebuffer for the headless host (GCLS / GPSET / GLINE / GBOX / GFILL / GCIRCLE / GPRINT)
//! with a PNG/PPM screenshot writer (no external crates).

pub struct Framebuffer {
    pub w: i64,
    pub h: i64,
    pub px: Vec<u32>,
    pub color: u32,
}

pub const BLACK: u32 = 0xFF00_0000;
pub const WHITE: u32 = 0xFFFF_FFFF;

impl Framebuffer {
    pub fn new(w: i64, h: i64) -> Self {
        Framebuffer { w, h, px: vec![BLACK; (w * h) as usize], color: WHITE }
    }
    pub fn resize(&mut self, w: i64, h: i64) {
        *self = Framebuffer::new(w, h);
    }
    pub fn clear(&mut self, c: u32) {
        self.px.iter_mut().for_each(|p| *p = c);
    }
    pub fn pset(&mut self, x: i64, y: i64, c: u32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }
    pub fn get(&self, x: i64, y: i64) -> Option<u32> {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            Some(self.px[(y * self.w + x) as usize])
        } else {
            None
        }
    }
    pub fn line(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, c: u32) {
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            self.pset(x, y, c);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }
    pub fn rect(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, c: u32) {
        self.line(x0, y0, x1, y0, c);
        self.line(x1, y0, x1, y1, c);
        self.line(x1, y1, x0, y1, c);
        self.line(x0, y1, x0, y0, c);
    }
    pub fn fill(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, c: u32) {
        let (xa, xb) = (x0.min(x1).max(0), x0.max(x1).min(self.w - 1));
        let (ya, yb) = (y0.min(y1).max(0), y0.max(y1).min(self.h - 1));
        for y in ya..=yb {
            for x in xa..=xb {
                self.px[(y * self.w + x) as usize] = c;
            }
        }
    }
    pub fn circle(&mut self, cx: i64, cy: i64, r: i64, c: u32) {
        if r < 0 {
            return;
        }
        let (mut x, mut y, mut d) = (r, 0i64, 1 - r);
        while x >= y {
            for (px, py) in [(x, y), (y, x), (-y, x), (-x, y), (-x, -y), (-y, -x), (y, -x), (x, -y)] {
                self.pset(cx + px, cy + py, c);
            }
            y += 1;
            if d < 0 {
                d += 2 * y + 1;
            } else {
                x -= 1;
                d += 2 * (y - x) + 1;
            }
        }
    }
    /// 5x7 font, 6px advance. Lower case is drawn as upper case.
    pub fn text(&mut self, x: i64, y: i64, s: &str, c: u32) {
        let mut cx = x;
        for ch in s.chars() {
            if ch == '\n' {
                cx = x;
                continue;
            }
            let g = glyph(ch.to_ascii_uppercase());
            for (ry, row) in g.iter().enumerate() {
                for (rx, b) in row.bytes().enumerate() {
                    if b == b'#' {
                        self.pset(cx + rx as i64, y + ry as i64, c);
                    }
                }
            }
            cx += 6;
        }
    }

    /// Like `text`, with every font pixel drawn as a `scale`×`scale` block.
    pub fn text_scaled(&mut self, x: i64, y: i64, s: &str, scale: i64, c: u32) {
        let mut cx = x;
        for ch in s.chars() {
            let g = glyph(ch.to_ascii_uppercase());
            for (ry, row) in g.iter().enumerate() {
                for (rx, b) in row.bytes().enumerate() {
                    if b == b'#' {
                        let (px, py) = (cx + rx as i64 * scale, y + ry as i64 * scale);
                        self.fill(px, py, px + scale - 1, py + scale - 1, c);
                    }
                }
            }
            cx += 6 * scale;
        }
    }

    pub fn to_ppm(&self) -> Vec<u8> {
        let mut out = format!("P6\n{} {}\n255\n", self.w, self.h).into_bytes();
        for p in &self.px {
            out.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
        out
    }

    /// PNG with stored (uncompressed) deflate blocks.
    pub fn to_png(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity((self.w * self.h * 3 + self.h) as usize);
        for y in 0..self.h {
            raw.push(0);
            for x in 0..self.w {
                let p = self.px[(y * self.w + x) as usize];
                raw.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
            }
        }
        let mut z = vec![0x78, 0x01];
        let mut chunks = raw.chunks(65535).peekable();
        while let Some(ch) = chunks.next() {
            z.push(if chunks.peek().is_none() { 1 } else { 0 });
            z.extend_from_slice(&(ch.len() as u16).to_le_bytes());
            z.extend_from_slice(&(!(ch.len() as u16)).to_le_bytes());
            z.extend_from_slice(ch);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &v in &raw {
            a = (a + v as u32) % 65521;
            b = (b + a) % 65521;
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&(self.w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(self.h as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        for (ty, data) in [(b"IHDR", ihdr), (b"IDAT", z), (b"IEND", Vec::new())] {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let mut body = ty.to_vec();
            body.extend_from_slice(&data);
            out.extend_from_slice(&body);
            out.extend_from_slice(&crate::project::crc32(&body).to_be_bytes());
        }
        out
    }
}

const BOX: [&str; 7] = ["#####", "#...#", "#...#", "#...#", "#...#", "#...#", "#####"];

fn glyph(c: char) -> [&'static str; 7] {
    match c {
        ' ' => ["....."; 7],
        '0' => [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."],
        '1' => ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."],
        '2' => [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
        '3' => ["#####", "...#.", "..#..", "...#.", "....#", "#...#", ".###."],
        '4' => ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
        '5' => ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."],
        '6' => ["..##.", ".#...", "#....", "####.", "#...#", "#...#", ".###."],
        '7' => ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."],
        '8' => [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
        '9' => [".###.", "#...#", "#...#", ".####", "....#", "...#.", ".##.."],
        'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
        'C' => [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
        'D' => ["###..", "#..#.", "#...#", "#...#", "#...#", "#..#.", "###.."],
        'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
        'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        'G' => [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".####"],
        'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'I' => [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
        'J' => ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
        'K' => ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
        'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
        'M' => ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
        'N' => ["#...#", "##..#", "##..#", "#.#.#", "#..##", "#..##", "#...#"],
        'O' => [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'P' => ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
        'Q' => [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
        'R' => ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
        'S' => [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
        'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        'U' => ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'V' => ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
        'W' => ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"],
        'X' => ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
        'Y' => ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
        'Z' => ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
        '.' => [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."],
        ',' => [".....", ".....", ".....", ".....", ".##..", "..#..", ".#..."],
        ':' => [".....", ".##..", ".##..", ".....", ".##..", ".##..", "....."],
        ';' => [".....", ".##..", ".##..", ".....", ".##..", "..#..", ".#..."],
        '-' => [".....", ".....", ".....", "#####", ".....", ".....", "....."],
        '+' => [".....", "..#..", "..#..", "#####", "..#..", "..#..", "....."],
        '=' => [".....", ".....", "#####", ".....", "#####", ".....", "....."],
        '/' => ["....#", "...#.", "...#.", "..#..", ".#...", ".#...", "#...."],
        '!' => ["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."],
        '?' => [".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#.."],
        '(' => ["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#."],
        ')' => [".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#..."],
        '%' => ["##..#", "##..#", "...#.", "..#..", ".#...", "#..##", "#..##"],
        '#' => [".#.#.", ".#.#.", "#####", ".#.#.", "#####", ".#.#.", ".#.#."],
        '_' => [".....", ".....", ".....", ".....", ".....", ".....", "#####"],
        '*' => [".....", ".#.#.", "..#..", "#####", "..#..", ".#.#.", "....."],
        '<' => ["...#.", "..#..", ".#...", "#....", ".#...", "..#..", "...#."],
        '>' => [".#...", "..#..", "...#.", "....#", "...#.", "..#..", ".#..."],
        '[' => [".###.", ".#...", ".#...", ".#...", ".#...", ".#...", ".###."],
        ']' => [".###.", "...#.", "...#.", "...#.", "...#.", "...#.", ".###."],
        '\'' => ["..#..", "..#..", ".#...", ".....", ".....", ".....", "....."],
        '"' => [".#.#.", ".#.#.", ".....", ".....", ".....", ".....", "....."],
        '^' => ["..#..", ".#.#.", "#...#", ".....", ".....", ".....", "....."],
        '~' => [".....", ".....", ".##.#", "#.##.", ".....", ".....", "....."],
        '|' => ["..#..", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        '{' => ["...#.", "..#..", "..#..", ".#...", "..#..", "..#..", "...#."],
        '}' => [".#...", "..#..", "..#..", "...#.", "..#..", "..#..", ".#..."],
        '\\' => ["#....", ".#...", ".#...", "..#..", "...#.", "...#.", "....#"],
        '$' => ["..#..", ".####", "#.#..", ".###.", "..#.#", "####.", "..#.."],
        '&' => [".##..", "#..#.", "#.#..", ".#...", "#.#.#", "#..#.", ".##.#"],
        '@' => [".###.", "#...#", "#.###", "#.#.#", "#.###", "#....", ".####"],
        _ => BOX,
    }
}

fn hsv(h: f64, s: f64, v: f64) -> u32 {
    let c = v * s;
    let hp = (h % 360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as i64 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let q = |f: f64| ((f + m) * 255.0).round() as u32;
    0xFF00_0000 | (q(r) << 16) | (q(g) << 8) | q(b)
}

/// Launcher icon used when a project has none: a vertical gradient (hue derived from the app name)
/// with the app's first letter or digit. `size` is the edge length in pixels.
pub fn default_icon(name: &str, size: i64) -> Framebuffer {
    let hue = name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) % 360;
    let mut fb = Framebuffer::new(size, size);
    for y in 0..size {
        let t = y as f64 / size as f64;
        let c = hsv(hue as f64, 0.65, 0.95 - 0.35 * t);
        fb.fill(0, y, size - 1, y, c);
    }
    let letter = name.chars().find(|c| c.is_ascii_alphanumeric()).unwrap_or('P').to_ascii_uppercase().to_string();
    let scale = (size / 11).max(1);
    let (w, h) = (5 * scale, 7 * scale);
    let (x, y) = ((size - w) / 2, (size - h) / 2);
    fb.text_scaled(x + scale / 2, y + scale / 2, &letter, scale, 0xFF00_0000 | (0x20 << 16) | (0x20 << 8) | 0x30);
    fb.text_scaled(x, y, &letter, scale, WHITE);
    fb
}
