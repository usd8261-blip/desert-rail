pub const DUNE_COLUMNS: i32 = 12;
pub const DUNE_ROWS: i32 = 10;

pub struct Dune {
    pub x: f32,
    pub z: f32,
    peak: f32,
}

impl Dune {
    pub fn new(origin: i64, segment: i32, side: f32) -> Self {
        let seed = (origin / 20 + i64::from(segment)).rem_euclid(65_536) as f32;
        let z = segment as f32 * 20.0 + (seed * 1.74 + side).sin() * 8.0;
        let station = crate::route::Fork::from_position(origin, z).station();
        let setback = if side > 0.0 { (1.0 - (z - station.z).abs() / 44.0).max(0.0) * 17.0 } else { 0.0 };
        Self {
            x: side * (44.0 + (seed * 3.78).cos() * 12.0 + setback),
            z,
            peak: 5.3 + (seed * 2.56 + side).sin() * 3.7,
        }
    }

    pub fn vertex(&self, column: i32, row: i32) -> [f32; 3] {
        let u = 2.0 * column as f32 / DUNE_COLUMNS as f32 - 1.0;
        let v = 2.0 * row as f32 / DUNE_ROWS as f32 - 1.0;
        let y = self.peak * (1.0 - u * u).max(0.0).powf(1.7)
            * (1.0 - v * v).max(0.0).powf(1.5);
        [self.x + 15.0 * u + 3.0 * v, y, self.z + 15.0 * v + 3.0 * u]
    }

    fn height(&self, x: f32, z: f32) -> f32 {
        let dx = x - self.x;
        let dz = z - self.z;
        let u = (15.0 * dx - 3.0 * dz) / 216.0;
        let v = (15.0 * dz - 3.0 * dx) / 216.0;
        if u.abs() >= 1.0 || v.abs() >= 1.0 { return 0.0; }
        let column = (u + 1.0) * 0.5 * DUNE_COLUMNS as f32;
        let row = (v + 1.0) * 0.5 * DUNE_ROWS as f32;
        let i = (column as i32).min(DUNE_COLUMNS - 1);
        let j = (row as i32).min(DUNE_ROWS - 1);
        let s = column - i as f32;
        let t = row - j as f32;
        let b = self.vertex(i, j + 1)[1];
        let d = self.vertex(i + 1, j)[1];
        if s + t <= 1.0 {
            self.vertex(i, j)[1] * (1.0 - s - t) + b * t + d * s
        } else {
            self.vertex(i + 1, j + 1)[1] * (s + t - 1.0) + b * (1.0 - s) + d * (1.0 - t)
        }
    }
}

pub fn height(origin: i64, x: f32, z: f32) -> f32 {
    if x.abs() <= 14.0 { return 0.0; }
    let segment = (z / 20.0).floor() as i32;
    (segment - 1..=segment + 2).map(|i| Dune::new(origin, i, x.signum()).height(x, z))
        .fold(0.0, f32::max)
}
