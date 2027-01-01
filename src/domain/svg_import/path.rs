//! SVG path data: read into absolute segments, transformed, and written back
//! as `android:pathData`.

use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    Move(f32, f32),
    Line(f32, f32),
    /// Two control points and the end.
    Cubic(f32, f32, f32, f32, f32, f32),
    Quad(f32, f32, f32, f32),
    Arc { rx: f32, ry: f32, rotation: f32, large: bool, sweep: bool, x: f32, y: f32 },
    Close,
}

/// An affine transform, SVG's `matrix(a b c d e f)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix([f32; 6]);

impl Matrix {
    pub const IDENTITY: Matrix = Matrix([1., 0., 0., 1., 0., 0.]);

    pub fn translate(x: f32, y: f32) -> Matrix {
        Matrix([1., 0., 0., 1., x, y])
    }

    /// `self` after `inner`: a child's transform within its parent's.
    pub fn then(self, inner: Matrix) -> Matrix {
        let ([a, b, c, d, e, f], [g, h, i, j, k, l]) = (self.0, inner.0);
        Matrix([a * g + c * h, b * g + d * h, a * i + c * j, b * i + d * j, a * k + c * l + e, b * k + d * l + f])
    }

    /// A `transform` attribute, its functions applied left to right.
    pub fn parse(text: &str) -> Matrix {
        let mut out = Matrix::IDENTITY;
        let mut rest = text;
        while let Some(open) = rest.find('(') {
            let name = rest[..open].trim_start_matches([' ', ',', '\n', '\t']).trim();
            let close = rest[open..].find(')').map_or(rest.len(), |c| open + c);
            let mut numbers = Reader::new(&rest[open + 1..close]);
            let args: Vec<f32> = std::iter::from_fn(|| numbers.number()).collect();
            let arg = |i: usize| args.get(i).copied();
            let next = match (name, arg(0)) {
                ("matrix", _) if args.len() == 6 => Matrix([args[0], args[1], args[2], args[3], args[4], args[5]]),
                ("translate", Some(x)) => Matrix::translate(x, arg(1).unwrap_or(0.)),
                ("scale", Some(x)) => Matrix([x, 0., 0., arg(1).unwrap_or(x), 0., 0.]),
                ("rotate", Some(degrees)) => {
                    let (sin, cos) = degrees.to_radians().sin_cos();
                    let (cx, cy) = (arg(1).unwrap_or(0.), arg(2).unwrap_or(0.));
                    Matrix::translate(cx, cy).then(Matrix([cos, sin, -sin, cos, 0., 0.])).then(Matrix::translate(-cx, -cy))
                }
                ("skewX", Some(degrees)) => Matrix([1., 0., degrees.to_radians().tan(), 1., 0., 0.]),
                ("skewY", Some(degrees)) => Matrix([1., degrees.to_radians().tan(), 0., 1., 0., 0.]),
                _ => Matrix::IDENTITY,
            };
            out = out.then(next);
            rest = rest.get(close + 1..).unwrap_or_default();
        }
        out
    }

    fn point(self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }

    /// How much lengths grow, for stroke widths.
    pub fn scale(self) -> f32 {
        let [a, b, c, d, ..] = self.0;
        (a * d - b * c).abs().sqrt()
    }

    fn is_translation(self) -> bool {
        self.0[..4] == [1., 0., 0., 1.]
    }
}

/// Numbers and commands of path data, which may run into each other
/// (`1.5.5-2`, an arc's flags `011`).
struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        Self { text: text.as_bytes(), at: 0 }
    }

    fn skip(&mut self) {
        while self.text.get(self.at).is_some_and(|b| b.is_ascii_whitespace() || *b == b',') {
            self.at += 1;
        }
    }

    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.text.get(self.at)?;
        (c.is_ascii_alphabetic()).then(|| {
            self.at += 1;
            c
        })
    }

    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.at;
        let mut i = self.at;
        let byte = |i: usize| self.text.get(i).copied().unwrap_or(0);
        if matches!(byte(i), b'+' | b'-') {
            i += 1;
        }
        while byte(i).is_ascii_digit() {
            i += 1;
        }
        if byte(i) == b'.' {
            i += 1;
            while byte(i).is_ascii_digit() {
                i += 1;
            }
        }
        if matches!(byte(i), b'e' | b'E') && (byte(i + 1).is_ascii_digit() || (matches!(byte(i + 1), b'+' | b'-') && byte(i + 2).is_ascii_digit())) {
            i += 2;
            while byte(i).is_ascii_digit() {
                i += 1;
            }
        }
        let value = std::str::from_utf8(&self.text[start..i]).ok()?.parse().ok().filter(|v: &f32| v.is_finite())?;
        self.at = i;
        Some(value)
    }

    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let flag = match self.text.get(self.at)? {
            b'0' => false,
            b'1' => true,
            _ => return None,
        };
        self.at += 1;
        Some(flag)
    }

    fn numbers<const N: usize>(&mut self) -> Option<[f32; N]> {
        let mut out = [0.; N];
        for value in &mut out {
            *value = self.number()?;
        }
        Some(out)
    }
}

/// `d` as absolute segments, up to the first thing that can't be read (as
/// browsers draw it).
pub fn parse(d: &str) -> Vec<Segment> {
    let mut reader = Reader::new(d);
    let mut out = Vec::new();
    // The point, the subpath's start, and the last control point by kind.
    let (mut x, mut y, mut start) = (0., 0., (0., 0.));
    let (mut cubic, mut quad): (Option<(f32, f32)>, Option<(f32, f32)>) = (None, None);
    let mut command = None;
    loop {
        if let Some(c) = reader.command() {
            command = Some(c);
        } else if command.is_none_or(|c| c.eq_ignore_ascii_case(&b'z')) {
            break;
        }
        let Some(c) = command else { break };
        let (dx, dy) = if c.is_ascii_lowercase() { (x, y) } else { (0., 0.) };
        let (mut next_cubic, mut next_quad) = (None, None);
        let segment = match c.to_ascii_uppercase() {
            b'M' => reader.numbers::<2>().map(|[a, b]| Segment::Move(a + dx, b + dy)),
            b'L' => reader.numbers::<2>().map(|[a, b]| Segment::Line(a + dx, b + dy)),
            b'H' => reader.number().map(|a| Segment::Line(a + dx, y)),
            b'V' => reader.number().map(|b| Segment::Line(x, b + dy)),
            b'C' => reader.numbers::<6>().map(|[a, b, e, f, g, h]| {
                next_cubic = Some((e + dx, f + dy));
                Segment::Cubic(a + dx, b + dy, e + dx, f + dy, g + dx, h + dy)
            }),
            b'S' => reader.numbers::<4>().map(|[e, f, g, h]| {
                let (a, b) = cubic.map_or((x, y), |(cx, cy)| (2. * x - cx, 2. * y - cy));
                next_cubic = Some((e + dx, f + dy));
                Segment::Cubic(a, b, e + dx, f + dy, g + dx, h + dy)
            }),
            b'Q' => reader.numbers::<4>().map(|[a, b, e, f]| {
                next_quad = Some((a + dx, b + dy));
                Segment::Quad(a + dx, b + dy, e + dx, f + dy)
            }),
            b'T' => reader.numbers::<2>().map(|[e, f]| {
                let (a, b) = quad.map_or((x, y), |(cx, cy)| (2. * x - cx, 2. * y - cy));
                next_quad = Some((a, b));
                Segment::Quad(a, b, e + dx, f + dy)
            }),
            b'A' => reader.numbers::<3>().and_then(|[rx, ry, rotation]| {
                let (large, sweep) = (reader.flag()?, reader.flag()?);
                let [a, b] = reader.numbers::<2>()?;
                Some(Segment::Arc { rx: rx.abs(), ry: ry.abs(), rotation, large, sweep, x: a + dx, y: b + dy })
            }),
            b'Z' => Some(Segment::Close),
            _ => None,
        };
        let Some(segment) = segment else { break };
        // A path starts with a move.
        if out.is_empty() && !matches!(segment, Segment::Move(..)) {
            break;
        }
        match segment {
            Segment::Move(a, b) => {
                (x, y, start) = (a, b, (a, b));
                // Further pairs are lines.
                command = Some(if c == b'm' { b'l' } else { b'L' });
            }
            Segment::Close => (x, y) = start,
            Segment::Line(a, b) | Segment::Cubic(.., a, b) | Segment::Quad(.., a, b) | Segment::Arc { x: a, y: b, .. } => (x, y) = (a, b),
        }
        (cubic, quad) = (next_cubic, next_quad);
        out.push(segment);
    }
    out
}

/// An arc as cubic curves, from `(x0, y0)` (the SVG implementation notes'
/// center parameterization).
fn arc_to_cubics(x0: f32, y0: f32, rx: f32, ry: f32, rotation: f32, large: bool, sweep: bool, x: f32, y: f32) -> Vec<Segment> {
    if (x0, y0) == (x, y) {
        return Vec::new();
    }
    if rx <= 0. || ry <= 0. {
        return vec![Segment::Line(x, y)];
    }
    let (sin, cos) = rotation.to_radians().sin_cos();
    let (hx, hy) = ((x0 - x) / 2., (y0 - y) / 2.);
    let (px, py) = (cos * hx + sin * hy, -sin * hx + cos * hy);
    // Radii too small for the ends are grown.
    let grow = ((px * px) / (rx * rx) + (py * py) / (ry * ry)).sqrt().max(1.);
    let (rx, ry) = (rx * grow, ry * grow);
    let below = rx * rx * py * py + ry * ry * px * px;
    let factor = ((rx * rx * ry * ry - below).max(0.) / below).sqrt() * if large == sweep { -1. } else { 1. };
    let (cxp, cyp) = (factor * rx * py / ry, -factor * ry * px / rx);
    let (cx, cy) = (cos * cxp - sin * cyp + (x0 + x) / 2., sin * cxp + cos * cyp + (y0 + y) / 2.);
    let angle = |ux: f32, uy: f32| uy.atan2(ux);
    let from = angle((px - cxp) / rx, (py - cyp) / ry);
    let mut turn = angle((-px - cxp) / rx, (-py - cyp) / ry) - from;
    if sweep && turn < 0. {
        turn += std::f32::consts::TAU;
    } else if !sweep && turn > 0. {
        turn -= std::f32::consts::TAU;
    }
    let pieces = ((turn.abs() / std::f32::consts::FRAC_PI_2) - 1e-3).ceil().max(1.);
    let step = turn / pieces;
    let handle = 4. / 3. * (step / 4.).tan();
    let point = |t: f32| {
        let (s, c) = t.sin_cos();
        (cx + rx * c * cos - ry * s * sin, cy + rx * c * sin + ry * s * cos)
    };
    let tangent = |t: f32| {
        let (s, c) = t.sin_cos();
        (-rx * s * cos - ry * c * sin, -rx * s * sin + ry * c * cos)
    };
    (0..pieces as u32)
        .map(|i| {
            let (a, b) = (from + step * i as f32, from + step * (i + 1) as f32);
            let ((ax, ay), (bx, by)) = (point(a), point(b));
            let ((tax, tay), (tbx, tby)) = (tangent(a), tangent(b));
            // The last piece ends exactly on the arc's end.
            let end = if i + 1 == pieces as u32 { (x, y) } else { (bx, by) };
            Segment::Cubic(ax + handle * tax, ay + handle * tay, bx - handle * tbx, by - handle * tby, end.0, end.1)
        })
        .collect()
}

pub fn transform(segments: Vec<Segment>, matrix: Matrix) -> Vec<Segment> {
    if matrix == Matrix::IDENTITY {
        return segments;
    }
    let mut out = Vec::with_capacity(segments.len());
    // The untransformed point, which an arc starts from.
    let (mut at, mut start) = ((0., 0.), (0., 0.));
    for segment in segments {
        let p = |x, y| matrix.point(x, y);
        match segment {
            Segment::Move(x, y) => {
                (at, start) = ((x, y), (x, y));
                let (x, y) = p(x, y);
                out.push(Segment::Move(x, y));
            }
            Segment::Line(x, y) => {
                at = (x, y);
                let (x, y) = p(x, y);
                out.push(Segment::Line(x, y));
            }
            Segment::Cubic(a, b, c, d, x, y) => {
                at = (x, y);
                let ((a, b), (c, d), (x, y)) = (p(a, b), p(c, d), p(x, y));
                out.push(Segment::Cubic(a, b, c, d, x, y));
            }
            Segment::Quad(a, b, x, y) => {
                at = (x, y);
                let ((a, b), (x, y)) = (p(a, b), p(x, y));
                out.push(Segment::Quad(a, b, x, y));
            }
            // A moved arc is still one; anything else bends it into curves.
            Segment::Arc { rx, ry, rotation, large, sweep, x, y } if matrix.is_translation() => {
                at = (x, y);
                let (x, y) = p(x, y);
                out.push(Segment::Arc { rx, ry, rotation, large, sweep, x, y });
            }
            Segment::Arc { rx, ry, rotation, large, sweep, x, y } => {
                let curves = arc_to_cubics(at.0, at.1, rx, ry, rotation, large, sweep, x, y);
                at = (x, y);
                out.extend(transform(curves, matrix));
            }
            Segment::Close => {
                at = start;
                out.push(Segment::Close);
            }
        }
    }
    out
}

/// A number with at most three decimals.
pub fn format(value: f32) -> String {
    let mut text = format!("{value:.3}");
    while text.contains('.') && (text.ends_with('0') || text.ends_with('.')) {
        text.pop();
    }
    if text == "-0" { "0".to_owned() } else { text }
}

pub fn write(segments: &[Segment]) -> String {
    let n = format;
    let mut out = String::new();
    for segment in segments {
        let _ = match *segment {
            Segment::Move(x, y) => write!(out, "M{},{}", n(x), n(y)),
            Segment::Line(x, y) => write!(out, "L{},{}", n(x), n(y)),
            Segment::Cubic(a, b, c, d, x, y) => write!(out, "C{},{} {},{} {},{}", n(a), n(b), n(c), n(d), n(x), n(y)),
            Segment::Quad(a, b, x, y) => write!(out, "Q{},{} {},{}", n(a), n(b), n(x), n(y)),
            Segment::Arc { rx, ry, rotation, large, sweep, x, y } => write!(out, "A{},{} {} {} {} {},{}", n(rx), n(ry), n(rotation), u8::from(large), u8::from(sweep), n(x), n(y)),
            Segment::Close => write!(out, "Z"),
        };
    }
    out
}

pub fn rect(x: f32, y: f32, w: f32, h: f32, rx: f32, ry: f32) -> Vec<Segment> {
    let (right, bottom) = (x + w, y + h);
    if rx <= 0. || ry <= 0. {
        return vec![Segment::Move(x, y), Segment::Line(right, y), Segment::Line(right, bottom), Segment::Line(x, bottom), Segment::Close];
    }
    let corner = |x, y| Segment::Arc { rx, ry, rotation: 0., large: false, sweep: true, x, y };
    vec![
        Segment::Move(x + rx, y),
        Segment::Line(right - rx, y),
        corner(right, y + ry),
        Segment::Line(right, bottom - ry),
        corner(right - rx, bottom),
        Segment::Line(x + rx, bottom),
        corner(x, bottom - ry),
        Segment::Line(x, y + ry),
        corner(x + rx, y),
        Segment::Close,
    ]
}

pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<Segment> {
    let half = |x| Segment::Arc { rx, ry, rotation: 0., large: false, sweep: true, x, y: cy };
    vec![Segment::Move(cx - rx, cy), half(cx + rx), half(cx - rx), Segment::Close]
}

/// A `<polyline>`'s or `<polygon>`'s `points`.
pub fn polyline(points: &str, closed: bool) -> Vec<Segment> {
    let mut reader = Reader::new(points);
    let mut out: Vec<Segment> = Vec::new();
    while let Some([x, y]) = reader.numbers::<2>() {
        out.push(if out.is_empty() { Segment::Move(x, y) } else { Segment::Line(x, y) });
    }
    if closed && out.len() > 1 {
        out.push(Segment::Close);
    }
    out
}
