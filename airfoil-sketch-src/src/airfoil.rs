//! Airfoil profile sources and geometry.
//!
//! NACA 4- and 5-digit profiles are generated from their equations. Named
//! profiles come from bundled coordinate tables, and any other profile can be
//! given as Selig or Lednicer `.dat` text. Every source ends up as an upper and
//! a lower surface in normalized chord coordinates, resampled to the requested
//! number of points.

use std::f64::consts::PI;

use crate::catalog;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug)]
pub struct Profile {
    /// Trailing edge to leading edge.
    pub upper: Vec<Point>,
    /// Leading edge to trailing edge.
    pub lower: Vec<Point>,
    pub trailing_edge_closed: bool,
    /// Normalized chord gap between the two trailing-edge points, 0 when closed.
    pub trailing_edge_gap: f64,
    pub canonical_name: String,
}

impl Profile {
    pub fn total_points(&self) -> usize {
        self.upper.len() + self.lower.len() - 2
    }

    /// `count` points evenly spaced on the straight segment from the lower
    /// trailing-edge point to the upper trailing-edge point, excluding both
    /// ends and following the line from lower to upper. The points are
    /// collinear with the two ends, so the segment stays a straight line.
    pub fn trailing_edge_interior(&self, count: usize) -> Vec<Point> {
        if count == 0 || self.upper.is_empty() || self.lower.is_empty() {
            return Vec::new();
        }
        let upper = self.upper[0];
        let lower = self.lower[self.lower.len() - 1];
        (1..=count)
            .map(|step| {
                let t = step as f64 / (count + 1) as f64;
                Point {
                    x: lower.x + (upper.x - lower.x) * t,
                    y: lower.y + (upper.y - lower.y) * t,
                }
            })
            .collect()
    }

    /// Shift the two surfaces symmetrically so their trailing-edge points are
    /// exactly `gap_mm` apart at this chord. The taper is linear in chordwise
    /// position, so the leading edge and the camber line stay where they are.
    ///
    /// Both trailing-edge x coordinates are snapped together first, so the
    /// closing segment is vertical in profile coordinates and its length is the
    /// y difference. That keeps the target exact for files whose two trailing
    /// edge points do not share an x, and after chord scaling, tilt and origin.
    pub fn set_trailing_edge_gap(&mut self, gap_mm: f64, chord: f64) -> Result<(), AirfoilError> {
        if !gap_mm.is_finite() || gap_mm < 0.0 {
            return Err(AirfoilError::Invalid(
                "the trailing edge gap must be zero or greater, in mm".into(),
            ));
        }
        if !chord.is_finite() || chord <= 0.0 {
            return Err(AirfoilError::Invalid(
                "the chord must be greater than zero".into(),
            ));
        }
        if self.upper.len() < 2 || self.lower.len() < 2 {
            return Err(AirfoilError::Invalid(
                "each surface needs at least two points".into(),
            ));
        }

        let x_le = self.upper[self.upper.len() - 1].x;
        let x_te = 0.5 * (self.upper[0].x + self.lower[self.lower.len() - 1].x);
        let span = x_te - x_le;
        if !span.is_finite() || span <= 1e-9 {
            return Err(AirfoilError::Invalid(
                "the trailing edge must be to the right of the leading edge".into(),
            ));
        }

        self.upper[0].x = x_te;
        let lower_last = self.lower.len() - 1;
        self.lower[lower_last].x = x_te;

        let baseline = self.upper[0].y - self.lower[lower_last].y;
        let target = gap_mm / chord;
        let delta = target - baseline;
        let factor = |point: Point| ((point.x - x_le) / span).clamp(0.0, 1.0);

        for point in &mut self.upper {
            point.y += 0.5 * delta * factor(*point);
        }
        for point in &mut self.lower {
            point.y -= 0.5 * delta * factor(*point);
        }

        self.trailing_edge_closed = gap_mm <= 0.0;
        if self.trailing_edge_closed {
            // The two offsets meet exactly; share one point so the splines join.
            self.lower[lower_last] = self.upper[0];
            self.trailing_edge_gap = 0.0;
        } else {
            self.trailing_edge_gap = target;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum AirfoilError {
    Invalid(String),
    Unknown(String),
}

impl AirfoilError {
    pub fn into_plugin(self, field: &str) -> crate::PluginError {
        let message = match self {
            AirfoilError::Invalid(m) | AirfoilError::Unknown(m) => m,
        };
        crate::invalid(field, message)
    }
}

/// Build a profile from the dialog's choices. A named selection wins, then
/// custom coordinates, then the free-text NACA / named field.
pub fn build(
    named: &str,
    airfoil: &str,
    coordinates: &str,
    points: usize,
) -> Result<Profile, AirfoilError> {
    if !named.trim().is_empty() {
        return from_catalog(named, points);
    }
    let text = airfoil.trim();
    let coords = coordinates.trim();
    if !coords.is_empty() || text.eq_ignore_ascii_case("custom") {
        return from_custom(coords, points);
    }
    from_name(text, points)
}

/// Build from a name alone: NACA, a bundled profile, or `custom` (which the
/// caller must supply coordinates for separately).
pub fn from_name(name: &str, points: usize) -> Result<Profile, AirfoilError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AirfoilError::Invalid(
            "give a NACA code, a named profile, or `custom`".into(),
        ));
    }
    if name.eq_ignore_ascii_case("custom") {
        return Err(AirfoilError::Invalid(
            "a custom airfoil needs coordinates".into(),
        ));
    }
    match try_naca(name)? {
        Some(naca) => Ok(generate_naca(&naca, points)),
        None => from_catalog(name, points),
    }
}

pub fn from_custom(text: &str, points: usize) -> Result<Profile, AirfoilError> {
    if text.trim().is_empty() {
        return Err(AirfoilError::Invalid(
            "a custom airfoil needs coordinates: paste Selig or Lednicer .dat text".into(),
        ));
    }
    parse_dat(text, "custom", points)
}

/// The display name a profile is stored under, without generating it.
pub fn canonical_name(name: &str) -> Result<String, AirfoilError> {
    if let Some(naca) = try_naca(name)? {
        return Ok(naca.canonical());
    }
    if let Some((display, _)) = catalog::lookup(name) {
        return Ok(display.to_string());
    }
    Err(unknown(name))
}

fn from_catalog(name: &str, points: usize) -> Result<Profile, AirfoilError> {
    let (display, data) = catalog::lookup(name).ok_or_else(|| unknown(name))?;
    parse_dat(data, display, points)
}

fn unknown(name: &str) -> AirfoilError {
    AirfoilError::Unknown(format!(
        "Unknown airfoil `{}`. Use a NACA 4- or 5-digit code (e.g. NACA 2412, NACA 23012), \
         a named profile ({}), or set the airfoil to `custom` and paste coordinates.",
        name,
        catalog::display_names().join(", ")
    ))
}

/// Points per surface for a requested total around the closed profile.
/// The leading and trailing edge are shared, so the total is `2 * side - 2`.
pub fn side_count(total: usize) -> usize {
    (total / 2 + 1).clamp(3, 251)
}

// ---------------------------------------------------------------------------
// NACA
// ---------------------------------------------------------------------------

enum Naca {
    Four {
        digits: String,
        m: f64,
        p: f64,
        t: f64,
    },
    Five {
        digits: String,
        l: u32,
        pcode: u32,
        reflex: bool,
        t: f64,
    },
}

impl Naca {
    fn canonical(&self) -> String {
        let digits = match self {
            Naca::Four { digits, .. } => digits,
            Naca::Five { digits, .. } => digits,
        };
        format!("NACA {digits}")
    }

    fn thickness(&self) -> f64 {
        match self {
            Naca::Four { t, .. } | Naca::Five { t, .. } => *t,
        }
    }

    /// Upper and lower surface points at chordwise station `x`.
    fn surface_at(&self, x: f64) -> (Point, Point) {
        let x = x.clamp(0.0, 1.0);
        let (camber, slope) = match self {
            Naca::Four { m, p, .. } => four_camber(*m, *p, x),
            Naca::Five {
                l, pcode, reflex, ..
            } => five_camber(*l, *pcode, *reflex, x),
        };
        let yt = thickness(self.thickness(), x);
        let theta = slope.atan();
        let (sin, cos) = theta.sin_cos();
        (
            Point {
                x: x - yt * sin,
                y: camber + yt * cos,
            },
            Point {
                x: x + yt * sin,
                y: camber - yt * cos,
            },
        )
    }
}

fn try_naca(text: &str) -> Result<Option<Naca>, AirfoilError> {
    let normalized: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let digits = if let Some(rest) = normalized.strip_prefix("NACA") {
        if rest.is_empty() {
            return Ok(None);
        }
        rest
    } else if (normalized.len() == 4 || normalized.len() == 5)
        && normalized.chars().all(|c| c.is_ascii_digit())
    {
        normalized.as_str()
    } else {
        return Ok(None);
    };

    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(AirfoilError::Invalid(format!(
            "`{text}` is not a NACA code; a NACA code is 4 or 5 digits, e.g. NACA 2412 or NACA 23012"
        )));
    }

    match digits.len() {
        4 => parse_four(digits).map(Some),
        5 => parse_five(digits).map(Some),
        _ => Err(AirfoilError::Invalid(format!(
            "`{text}` is not a NACA code; a NACA code is 4 or 5 digits, e.g. NACA 2412 or NACA 23012"
        ))),
    }
}

fn parse_four(digits: &str) -> Result<Naca, AirfoilError> {
    let b = digits.as_bytes();
    let m_digit = (b[0] - b'0') as u32;
    let p_digit = (b[1] - b'0') as u32;
    let thickness: u32 = digits[2..]
        .parse()
        .map_err(|_| AirfoilError::Invalid(format!("NACA {digits} has no valid thickness")))?;
    if thickness == 0 {
        return Err(AirfoilError::Invalid(format!(
            "NACA {digits} has zero thickness"
        )));
    }
    if m_digit > 0 && p_digit == 0 {
        return Err(AirfoilError::Invalid(format!(
            "NACA {digits}: a cambered profile needs a non-zero camber position (second digit)"
        )));
    }
    Ok(Naca::Four {
        digits: digits.to_string(),
        m: m_digit as f64 / 100.0,
        p: p_digit as f64 / 10.0,
        t: thickness as f64 / 100.0,
    })
}

fn parse_five(digits: &str) -> Result<Naca, AirfoilError> {
    let b = digits.as_bytes();
    let l = (b[0] - b'0') as u32;
    let pcode = (b[1] - b'0') as u32;
    let reflex_digit = (b[2] - b'0') as u32;
    let thickness: u32 = digits[3..]
        .parse()
        .map_err(|_| AirfoilError::Invalid(format!("NACA {digits} has no valid thickness")))?;
    if !(1..=5).contains(&pcode) {
        return Err(AirfoilError::Invalid(format!(
            "NACA {digits}: the second digit (camber position) must be 1 to 5"
        )));
    }
    if reflex_digit > 1 {
        return Err(AirfoilError::Invalid(format!(
            "NACA {digits}: the third digit must be 0 (simple) or 1 (reflexed)"
        )));
    }
    if reflex_digit == 1 && pcode == 1 {
        return Err(AirfoilError::Invalid(format!(
            "NACA {digits}: a reflexed 5-digit profile is defined for camber positions 2 to 5"
        )));
    }
    if thickness == 0 {
        return Err(AirfoilError::Invalid(format!(
            "NACA {digits} has zero thickness"
        )));
    }
    Ok(Naca::Five {
        digits: digits.to_string(),
        l,
        pcode,
        reflex: reflex_digit == 1,
        t: thickness as f64 / 100.0,
    })
}

fn generate_naca(naca: &Naca, total: usize) -> Profile {
    let n = side_count(total);
    let xs: Vec<f64> = (0..n)
        .map(|i| 0.5 * (1.0 - (PI * i as f64 / (n - 1) as f64).cos()))
        .collect();

    let mut upper: Vec<Point> = xs.iter().rev().map(|&x| naca.surface_at(x).0).collect();
    let mut lower: Vec<Point> = xs.iter().map(|&x| naca.surface_at(x).1).collect();

    // The closed trailing edge and the leading edge are shared exactly.
    let leading_edge = upper[n - 1];
    let trailing_edge = Point { x: 1.0, y: 0.0 };
    upper[0] = trailing_edge;
    lower[0] = leading_edge;
    lower[n - 1] = trailing_edge;

    Profile {
        upper,
        lower,
        trailing_edge_closed: true,
        trailing_edge_gap: 0.0,
        canonical_name: naca.canonical(),
    }
}

fn four_camber(m: f64, p: f64, x: f64) -> (f64, f64) {
    if m == 0.0 || p <= 0.0 {
        return (0.0, 0.0);
    }
    if x < p {
        let yc = m / (p * p) * (2.0 * p * x - x * x);
        let slope = 2.0 * m / (p * p) * (p - x);
        (yc, slope)
    } else {
        let q = 1.0 - p;
        let yc = m / (q * q) * ((1.0 - 2.0 * p) + 2.0 * p * x - x * x);
        let slope = 2.0 * m / (q * q) * (p - x);
        (yc, slope)
    }
}

/// Five-digit camber line. Coefficients are tabulated for a design lift
/// coefficient of 0.3 and scale linearly with the first digit.
fn five_camber(l: u32, pcode: u32, reflex: bool, x: f64) -> (f64, f64) {
    let (r, k1, k2k) = if reflex {
        match pcode {
            2 => (0.130, 51.990, 0.000764),
            3 => (0.217, 15.793, 0.00677),
            4 => (0.318, 6.520, 0.0303),
            5 => (0.441, 3.191, 0.1355),
            _ => (0.0, 0.0, 0.0),
        }
    } else {
        match pcode {
            1 => (0.0580, 361.40, 0.0),
            2 => (0.126, 51.640, 0.0),
            3 => (0.2025, 15.957, 0.0),
            4 => (0.290, 6.643, 0.0),
            5 => (0.391, 3.230, 0.0),
            _ => (0.0, 0.0, 0.0),
        }
    };
    if r <= 0.0 {
        return (0.0, 0.0);
    }
    let k1 = k1 * (l as f64) / 2.0;

    if reflex {
        if x < r {
            let yc = k1 / 6.0
                * ((x - r).powi(3) - k2k * (1.0 - r).powi(3) * x - r.powi(3) * x + r.powi(3));
            let slope = k1 / 6.0 * (3.0 * (x - r).powi(2) - k2k * (1.0 - r).powi(3) - r.powi(3));
            (yc, slope)
        } else {
            let yc = k1 / 6.0
                * (k2k * (x - r).powi(3) - k2k * (1.0 - r).powi(3) * x - r.powi(3) * x + r.powi(3));
            let slope =
                k1 / 6.0 * (3.0 * k2k * (x - r).powi(2) - k2k * (1.0 - r).powi(3) - r.powi(3));
            (yc, slope)
        }
    } else if x < r {
        let yc = k1 / 6.0 * (x.powi(3) - 3.0 * r * x * x + r * r * (3.0 - r) * x);
        let slope = k1 / 6.0 * (3.0 * x * x - 6.0 * r * x + r * r * (3.0 - r));
        (yc, slope)
    } else {
        let yc = k1 * r.powi(3) / 6.0 * (1.0 - x);
        let slope = -k1 * r.powi(3) / 6.0;
        (yc, slope)
    }
}

fn thickness(t: f64, x: f64) -> f64 {
    let x = x.max(0.0);
    5.0 * t
        * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x.powi(3)
            - 0.1036 * x.powi(4))
}

// ---------------------------------------------------------------------------
// Coordinate files (Selig and Lednicer)
// ---------------------------------------------------------------------------

fn parse_dat(text: &str, display: &str, total: usize) -> Result<Profile, AirfoilError> {
    let pairs = parse_pairs(text);
    if pairs.len() < 4 {
        return Err(AirfoilError::Invalid(
            "the coordinates hold fewer than four pairs of numbers".into(),
        ));
    }

    // Lednicer: a first line with two point counts, then each surface from the
    // leading edge to the trailing edge.
    if let Some((upper_count, lower_count)) = lednicer_counts(&pairs) {
        let upper_start = 1;
        let lower_start = 1 + upper_count;
        let upper_block = &pairs[upper_start..lower_start];
        let lower_block = &pairs[lower_start..lower_start + lower_count];
        let upper_src: Vec<Point> = upper_block.iter().rev().copied().collect();
        let lower_src: Vec<Point> = lower_block.to_vec();
        let closed = dist(upper_src[0], *lower_src.last().unwrap()) <= 1e-6;
        return build_from_sides(&upper_src, &lower_src, closed, display, total);
    }

    // Selig: trailing edge, upper surface, leading edge, lower surface, trailing
    // edge. Some files stop at the lower trailing edge without repeating it.
    let points = dedupe(&pairs);
    if points.len() < 4 {
        return Err(AirfoilError::Invalid(
            "the coordinates hold fewer than four distinct points".into(),
        ));
    }
    let leading = points
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| a.x.total_cmp(&b.x))
        .map(|(i, _)| i)
        .unwrap_or(0);
    if leading == 0 || leading == points.len() - 1 {
        return Err(AirfoilError::Invalid(
            "the coordinates do not look like an airfoil: the leading edge (smallest x) must be in \
             the middle of the list. Use Selig order (trailing edge, upper surface, leading edge, \
             lower surface, trailing edge) or Lednicer with point counts on the first line."
                .into(),
        ));
    }

    let upper_src = &points[..=leading];
    let lower_src = &points[leading..];
    let closed = dist(upper_src[0], *lower_src.last().unwrap()) <= 1e-6;
    build_from_sides(upper_src, lower_src, closed, display, total)
}

fn build_from_sides(
    upper_src: &[Point],
    lower_src: &[Point],
    closed: bool,
    display: &str,
    total: usize,
) -> Result<Profile, AirfoilError> {
    if upper_src.len() < 2 || lower_src.len() < 2 {
        return Err(AirfoilError::Invalid(
            "each surface needs at least two points".into(),
        ));
    }
    let n = side_count(total);
    let mut upper = resample(upper_src, n);
    let mut lower = resample(lower_src, n);

    // Share the leading edge exactly, and the trailing edge when the file closes.
    lower[0] = upper[n - 1];
    if closed {
        lower[n - 1] = upper[0];
    }
    let gap = if closed {
        0.0
    } else {
        dist(upper[0], lower[n - 1])
    };

    Ok(Profile {
        upper,
        lower,
        trailing_edge_closed: closed,
        trailing_edge_gap: gap,
        canonical_name: display.to_string(),
    })
}

fn parse_pairs(text: &str) -> Vec<Point> {
    let mut pairs = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with('!') {
            continue;
        }
        // The host draws a string field as a single line, so a pasted `.dat` file
        // can arrive with its line breaks collapsed into spaces. Pair every run of
        // numbers on the line, not just the first two, so the same text parses
        // whether or not it kept its newlines.
        let numbers: Vec<f64> = line
            .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .filter(|token| !token.is_empty())
            .filter_map(|token| token.parse::<f64>().ok())
            .filter(|value| value.is_finite())
            .collect();
        for pair in numbers.as_chunks::<2>().0 {
            pairs.push(Point {
                x: pair[0],
                y: pair[1],
            });
        }
    }
    pairs
}

/// The two integer counts on a Lednicer file's first line, when the rest of the
/// file adds up to them.
fn lednicer_counts(pairs: &[Point]) -> Option<(usize, usize)> {
    if pairs.len() < 5 {
        return None;
    }
    let first = pairs[0];
    let upper = as_positive_count(first.x)?;
    let lower = as_positive_count(first.y)?;
    if upper.checked_add(lower) == Some(pairs.len() - 1) {
        Some((upper, lower))
    } else {
        None
    }
}

fn as_positive_count(value: f64) -> Option<usize> {
    if value.fract() == 0.0 && (2.0..=100_000.0).contains(&value) {
        Some(value as usize)
    } else {
        None
    }
}

fn dedupe(points: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    for &point in points {
        if out.last().is_none_or(|last| dist(*last, point) > 1e-12) {
            out.push(point);
        }
    }
    out
}

fn resample(source: &[Point], n: usize) -> Vec<Point> {
    let src = dedupe(source);
    if src.is_empty() {
        return Vec::new();
    }
    if src.len() == 1 {
        return vec![src[0]; n];
    }

    let mut cumulative = Vec::with_capacity(src.len());
    cumulative.push(0.0);
    for window in src.windows(2) {
        let next = cumulative.last().copied().unwrap_or(0.0) + dist(window[0], window[1]);
        cumulative.push(next);
    }
    let total = *cumulative.last().unwrap();

    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let t = if n <= 1 {
            0.0
        } else {
            0.5 * (1.0 - (PI * k as f64 / (n - 1) as f64).cos())
        };
        out.push(point_at(&src, &cumulative, t * total));
    }
    out[0] = src[0];
    out[n - 1] = *src.last().unwrap();
    out
}

fn point_at(source: &[Point], cumulative: &[f64], s: f64) -> Point {
    if s <= 0.0 {
        return source[0];
    }
    let total = *cumulative.last().unwrap();
    if s >= total {
        return *source.last().unwrap();
    }
    let mut i = 0;
    while i + 1 < cumulative.len() && cumulative[i + 1] < s {
        i += 1;
    }
    if i + 1 >= source.len() {
        return *source.last().unwrap();
    }
    let span = cumulative[i + 1] - cumulative[i];
    if span <= 0.0 {
        return source[i + 1];
    }
    let t = (s - cumulative[i]) / span;
    Point {
        x: source[i].x + (source[i + 1].x - source[i].x) * t,
        y: source[i].y + (source[i + 1].y - source[i].y) * t,
    }
}

fn dist(a: Point, b: Point) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}
