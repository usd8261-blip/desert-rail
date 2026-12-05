use crate::{DeleteObject, FillRect, Handle, Point, Rect, SelectObject, wide};
use crate::terrain::{self, Dune, DUNE_COLUMNS, DUNE_ROWS};
use crate::game::{Action, BENCH_X, BENCH_Z, DECK, Game, PUMP_PRICE, House, SiteKind, STEPS, Zombie, DAY_LENGTH, WAGON_LENGTH, WAGON_METAL, WAGON_WOOD};

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateSolidBrush(color: u32) -> Handle;
    fn GetStockObject(index: i32) -> Handle;
    fn Polygon(dc: Handle, points: *const Point, count: i32) -> i32;
    fn SetTextColor(dc: Handle, color: u32) -> u32;
    fn SetBkMode(dc: Handle, mode: i32) -> i32;
    fn TextOutW(dc: Handle, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn CreateFontW(height: i32, width: i32, escape: i32, orientation: i32,
        weight: i32, italic: u32, underline: u32, strike: u32, charset: u32,
        output: u32, clip: u32, quality: u32, pitch: u32, face: *const u16) -> Handle;
}

pub(crate) type Color = [u8; 3];
pub(crate) type Vertex = [f32; 3];
const INK: Color = [27, 35, 38];
const WHITE: Color = [255, 242, 211];
const GOLD: Color = [249, 183, 81];
const SAND: Color = [194, 143, 94];

fn rgb([r, g, b]: Color) -> u32 { u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16) }

fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t) as u8)
}

fn rect(dc: Handle, x: i32, y: i32, w: i32, h: i32, color: Color) {
    unsafe {
        let brush = CreateSolidBrush(rgb(color));
        FillRect(dc, &Rect { left: x, top: y, right: x + w, bottom: y + h }, brush);
        DeleteObject(brush);
    }
}

fn label(dc: Handle, x: i32, y: i32, size: i32, color: Color, text: &str) {
    let text = wide(text);
    unsafe {
        let font = CreateFontW(-size, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
        let old = SelectObject(dc, font);
        SetTextColor(dc, rgb(color));
        SetBkMode(dc, 1);
        TextOutW(dc, x, y, text.as_ptr(), (text.len() - 1) as i32);
        SelectObject(dc, old);
        DeleteObject(font);
    }
}

struct Face {
    points: Vec<Point>,
    depth: f32,
    color: Color,
}

pub(crate) struct Scene {
    pub(crate) eye: Vertex,
    pub(crate) sin: f32,
    pub(crate) cos: f32,
    pub(crate) pitch_sin: f32,
    pub(crate) pitch_cos: f32,
    width: f32,
    height: f32,
    pub(crate) focal: f32,
    faces: Vec<Face>,
    storm: f32,
    darkness: f32,
    pub(crate) mesh: Option<Vec<([Vertex; 3], Color, Vertex)>>,
}

impl Scene {
    pub(crate) fn new(game: &Game, w: i32, h: i32) -> Self {
        let (sin, cos) = game.yaw.sin_cos();
        let (pitch_sin, pitch_cos) = game.pitch.sin_cos();
        let eye = if game.aboard {
            let radius = 16.0;
            [-sin * pitch_cos * radius, 3.0 - pitch_sin * radius,
                game.train - cos * pitch_cos * radius]
        } else {
            [game.x, game.eye_height(), game.z]
        };
        Self { eye, sin, cos, pitch_sin, pitch_cos, width: w as f32, height: h as f32,
            focal: (h as f32 * 0.83).min(w as f32 * 0.95), faces: Vec::new(), storm: game.storm(), darkness: game.darkness(), mesh: None }
    }

    fn face(&mut self, vertices: &[Vertex], color: Color) {
        if let Some(mesh) = &mut self.mesh {
            let a = std::array::from_fn::<_, 3, _>(|i| vertices[1][i] - vertices[0][i]);
            let b = std::array::from_fn::<_, 3, _>(|i| vertices[2][i] - vertices[0][i]);
            let mut normal = [a[1]*b[2] - a[2]*b[1], a[2]*b[0] - a[0]*b[2], a[0]*b[1] - a[1]*b[0]];
            if (0..3).map(|i| normal[i] * (self.eye[i] - vertices[0][i])).sum::<f32>() < 0.0 {
                normal = normal.map(|value| -value);
            }
            for edge in 1..vertices.len()-1 {
                mesh.push(([vertices[0], vertices[edge], vertices[edge+1]], color, normal));
            }
            return;
        }
        let mut view = [[0.0; 3]; 4];
        for (index, &[x, y, z]) in vertices.iter().enumerate() {
            let (x, y, z) = (x - self.eye[0], y - self.eye[1], z - self.eye[2]);
            let ahead = x * self.sin + z * self.cos;
            view[index] = [x * self.cos - z * self.sin, y * self.pitch_cos - ahead * self.pitch_sin,
                ahead * self.pitch_cos + y * self.pitch_sin];
        }
        let view = &view[..vertices.len()];
        const NEAR: f32 = 0.18;
        if view.iter().all(|v| v[2] < NEAR) { return; }
        let mut clipped = Vec::with_capacity(5);
        let mut prev = view[view.len() - 1];
        for &next in view {
            if (prev[2] < NEAR) != (next[2] < NEAR) {
                let t = (NEAR - prev[2]) / (next[2] - prev[2]);
                let mut cut = std::array::from_fn(|i| prev[i] + (next[i] - prev[i]) * t);
                cut[2] = NEAR;
                clipped.push(cut);
            }
            if next[2] >= NEAR { clipped.push(next); }
            prev = next;
        }
        let depth = view.iter().map(|v| v[2]).sum::<f32>() / view.len() as f32;
        let points: Vec<_> = clipped.into_iter().map(|[x, y, z]| Point {
            x: (self.width * 0.5 + x * self.focal / z) as i32,
            y: (self.height * 0.5 - y * self.focal / z) as i32,
        }).collect();
        if points.iter().all(|p| p.x < 0) || points.iter().all(|p| p.x > self.width as i32)
            || points.iter().all(|p| p.y < 0) || points.iter().all(|p| p.y > self.height as i32) { return; }
        let color = mix(color, [24,36,55], self.darkness * 0.60);
        let haze = mix(SAND, [24,36,55], self.darkness * 0.88);
        self.faces.push(Face { points, depth, color: mix(color, haze, ((depth - 28.0) / 270.0 + self.storm * (depth / 33.0).clamp(0.18, 0.92)).clamp(0.0, 0.96)) });
    }

    fn block(&mut self, [x, y, z]: Vertex, [w, h, d]: Vertex, color: Color) {
        let (a, b) = (x - w / 2.0, x + w / 2.0);
        let (c, e) = (z - d / 2.0, z + d / 2.0);
        let t = y + h;
        if self.eye[1] > t {
            self.face(&[[a,t,c],[a,t,e],[b,t,e],[b,t,c]], mix(color, WHITE, 0.24));
        }
        if self.eye[0] < a {
            self.face(&[[a,y,c],[a,y,e],[a,t,e],[a,t,c]], mix(color, INK, 0.25));
        }
        if self.eye[0] > b {
            self.face(&[[b,y,c],[b,y,e],[b,t,e],[b,t,c]], mix(color, INK, 0.15));
        }
        if self.eye[2] < c {
            self.face(&[[a,y,c],[b,y,c],[b,t,c],[a,t,c]], color);
        }
        if self.eye[2] > e {
            self.face(&[[a,y,e],[b,y,e],[b,t,e],[a,t,e]], color);
        }
    }

    fn cylinder(&mut self, center: Vertex, radius: f32, length: f32, axis: usize, color: Color) {
        const SIDES: usize = 14;
        let ring = |i: usize, end: f32| {
            let angle = i as f32 * std::f32::consts::TAU / SIDES as f32;
            let (sin, cos) = angle.sin_cos();
            let mut point = center;
            point[axis] += end * length * 0.5;
            point[(axis + 1) % 3] += cos * radius;
            point[(axis + 2) % 3] += sin * radius;
            point
        };

        for i in 0..SIDES {
            let (a, b) = (ring(i, -1.0), ring(i + 1, -1.0));
            let (c, d) = (ring(i, 1.0), ring(i + 1, 1.0));
            let outer = ring(i, 0.0);
            let facing: f32 = (0..3).filter(|&j| j != axis)
                .map(|j| (outer[j] - center[j]) * (self.eye[j] - outer[j]))
                .sum();
            if facing > -radius * radius * 0.18 {
                self.face(&[a, b, d, c], color);
            }
            let end = if self.eye[axis] < center[axis] { -1.0 } else { 1.0 };
            if (self.eye[axis] - center[axis]).abs() > length * 0.5 {
                let mut cap = center;
                cap[axis] += end * length * 0.5;
                self.face(&[cap, ring(i, end), ring(i + 1, end)], color);
            }
        }
    }

    fn flat(&mut self, x: f32, y: f32, z: f32, w: f32, d: f32, color: Color) {
        let (a, b) = (w / 2.0, d / 2.0);
        self.face(&[[x-a,y,z-b],[x+a,y,z-b],[x+a,y,z+b],[x-a,y,z+b]], color);
    }

    fn paint(mut self, dc: Handle) {
        self.faces.sort_unstable_by(|a, b| b.depth.total_cmp(&a.depth));
        unsafe {
            let pen = SelectObject(dc, GetStockObject(8));
            for face in self.faces {
                let brush = CreateSolidBrush(rgb(face.color));
                let old = SelectObject(dc, brush);
                Polygon(dc, face.points.as_ptr(), face.points.len() as i32);
                SelectObject(dc, old);
                DeleteObject(brush);
            }
            SelectObject(dc, pen);
        }
    }
}

pub(crate) fn scenery(scene: &mut Scene, game: &Game) {
    let at = scene.eye[2];
    let section = (at / 4.0).floor() as i32;
    for i in section - 34..section + 67 {
        let z = i as f32 * 4.0;
        scene.flat(0.0, 0.01, z, 4.8, 4.01, [155, 110, 75]);
        let nearby = (z - at).abs() < 67.0;
        for offset in [-1.5, -0.5, 0.5, 1.5] {
            if nearby {
                let timber = if offset < 0.0 { [94,65,52] } else { [106,73,55] };
                scene.block([0.0,0.015,z+offset], [3.34,0.089,0.28], timber);
                for x in [-1.12, 1.12] {
                    scene.block([x,0.103,z+offset], [0.34,0.04,0.26], [72,71,68]);
                }
            } else {
                scene.flat(0.0, 0.04, z + offset, 3.34, 0.28, [88, 59, 49]);
            }
        }
        for x in [-1.12, 1.12] {
            if nearby {
                scene.block([x,0.13,z], [0.078,0.10,4.0], [91,86,80]);
                scene.block([x,0.23,z], [0.14,0.055,4.0], [136,144,141]);
            } else {
                scene.flat(x, 0.14, z, 0.15, 4.0, [116,121,119]);
            }
        }
    }

    for i in (section / 5 - 8)..(section / 5 + 15) {
        for side in [-1.0, 1.0] {
            let dune = Dune::new(game.origin(), i, side);
            let (x, z) = (dune.x, dune.z);
            if (z - at).abs() > 200.0 { continue; }
            for row in 0..DUNE_ROWS {
                for column in 0..DUNE_COLUMNS {
                    let a = dune.vertex(column, row);
                    let b = dune.vertex(column, row + 1);
                    let c = dune.vertex(column + 1, row + 1);
                    let d = dune.vertex(column + 1, row);
                    let sand = [202, 149, 95];
                    scene.face(&[a, b, d], sand);
                    scene.face(&[b, c, d], sand);
                }
            }
            scene.block([x * 0.28, 0.0, z], [0.8, 0.44, 0.66], [137, 95, 70]);
            scene.flat(x * 0.28, 0.015, z + 2.0, 2.5, 0.7, [181, 124, 80]);
        }
    }
    for house in game.houses_near(at, 270.0) {
        let (x, z) = (house.x, house.z);
        match house.kind() {
            SiteKind::WaterTower => {
                let blue = [76,125,133];
                for dx in [-0.88, 0.88] {
                    for dz in [-0.86, 0.86] {
                        scene.block([x+dx,0.0,z+dz], [0.19,3.54,0.19], [107,78,59]);
                    }
                }
                scene.cylinder([x,4.27,z], 1.48, 1.80, 1, blue);
                for y in [3.62, 4.93] {
                    scene.cylinder([x,y,z], 1.52, 0.11, 1, [55,88,98]);
                }
                scene.cylinder([x,5.25,z], 1.53, 0.17, 1, [87,107,103]);
                let (sx, sz) = house.supplies();
                scene.block([sx,0.0,sz], [0.20,1.18,0.20], blue);
                scene.block([sx,1.02,sz], [0.42,0.20,0.22], [177,161,116]);
                if game.has_loot(house) {
                    scene.block([sx-x.signum()*0.32,0.0,sz], [0.37,0.52,0.37], [106,176,194]);
                }
                continue;
            }
            SiteKind::Wreck => {
                scene.block([x,0.22,z], [2.83,0.37,7.0], [91,79,64]);
                for dz in [-2.64, 2.52] {
                    scene.cylinder([x,0.42,z+dz], 0.43, 3.0, 0, [95,74,60]);
                }
                scene.block([x+x.signum()*1.34,0.59,z], [0.16,1.82,6.7], [147,86,60]);
                scene.block([x,0.59,z-3.34], [2.83,1.82,0.21], [132,79,57]);
                scene.block([x,0.59,z+3.15], [2.83,1.08,0.21], [143,87,63]);
                for dz in [-2.0, -0.5, 1.64] {
                    scene.block([x+0.87,2.38,z+dz], [0.92,0.13,0.26], [116,96,77]);
                }
                if game.has_loot(house) {
                    let (sx, sz) = house.supplies();
                    scene.block([sx,0.0,sz], [0.92,0.45,0.76], [96,104,97]);
                    scene.block([sx,0.45,sz], [0.79,0.18,0.71], [142,107,68]);
                    scene.block([sx,0.63,sz], [0.42,0.11,0.26], GOLD);
                }
                continue;
            }
            SiteKind::House => {}
        }
        let wall = match house.id % 8 {
            0 => [166,119,90], 2 => [161,139,112], 4 => [147,112,86], _ => [139,133,106],
        };
        let door = x - x.signum() * 3.35;
        scene.flat(x, 0.02, z, 7.2, 7.2, [132, 95, 72]);
        for dz in [-3.35, 3.35] {
            let outer = z + dz;
            scene.block([x,0.0,outer], [7.0,1.04,0.30], wall);
            scene.block([x,2.18,outer], [7.0,0.72,0.30], wall);
            for dx in [-2.18, 2.18] {
                scene.block([x+dx,1.04,outer], [2.64,1.14,0.30], wall);
            }
            let trim = [87,110,102];
            for dy in [1.01, 2.15] {
                scene.block([x,dy,outer], [1.90,0.11,0.43], trim);
            }
            for dx in [-0.88, 0.88] {
                scene.block([x+dx,1.07,outer], [0.11,1.08,0.39], trim);
                let shutter = x + dx * 1.43;
                scene.block([shutter,1.12,outer+dz.signum()*0.22], [0.52,0.99,0.11], [88,104,97]);
                for i in 0..5 {
                    scene.block([shutter,1.20+i as f32*0.17,outer+dz.signum()*0.29],
                        [0.43,0.025,0.047], [118,130,111]);
                }
            }
        }
        scene.block([x + x.signum() * 3.35, 0.0, z], [0.3, 2.9, 6.5], wall);
        for dz in [-2.15, 2.15] {
            scene.block([door, 0.0, z + dz], [0.3, 2.9, 2.5], wall);
        }
        scene.block([door, 2.15, z], [0.3, 0.75, 1.8], wall);
        let roof = [[x-3.85,2.9,z-3.8],[x-3.85,2.9,z+3.8],[x,4.0,z+3.8],[x,4.0,z-3.8],
                    [x+3.85,2.9,z-3.8],[x+3.85,2.9,z+3.8]];
        scene.face(&[roof[0],roof[1],roof[2],roof[3]], [111,66,56]);
        scene.face(&[roof[3],roof[2],roof[5],roof[4]], [130,77,59]);
        scene.face(&[roof[0],roof[3],roof[4]], wall);
        scene.face(&[roof[1],roof[2],roof[5]], wall);
        scene.block([x,3.98,z], [0.18,0.13,7.77], [114,75,60]);
        for dx in [-3.25, 3.25] {
            for dz in [-3.49, 3.49] {
                scene.block([x+dx,0.02,z+dz], [0.20,2.91,0.19], [105,81,62]);
            }
        }
        if (at-z).abs() < 70.0 {
            draw_house_interior(scene, house);
        }
        if game.has_loot(house) {
            scene.block([x,0.0,z], [1.08,0.55,0.86], [123,83,56]);
            scene.block([x,0.55,z], [1.14,0.13,0.91], [153,112,66]);
            scene.block([x,0.34,z-0.44], [0.21,0.16,0.04], GOLD);
        }
        if let Some((px, pz)) = house.pump() {
            let frame = [61,99,106];
            scene.block([px,0.0,pz], [1.50,0.17,0.98], [89,85,73]);
            scene.block([px,0.17,pz], [0.98,1.66,0.72], frame);
            scene.block([px,1.37,pz-0.37], [0.60,0.26,0.06], GOLD);
            scene.block([px,1.37,pz+0.37], [0.60,0.26,0.06], GOLD);
            scene.block([px+0.63,0.16,pz], [0.12,1.20,0.16], [55,57,51]);
            scene.block([px+0.54,1.3,pz], [0.30,0.13,0.16], [55,57,51]);
            scene.block([px,1.83,pz], [1.15,0.14,0.82], [112,134,124]);
        }
        scene.block([x.signum() * 4.7, 0.0, z], [0.17, 1.5, 0.17], [93,64,50]);
        scene.block([x.signum() * 4.7, 1.5, z], [0.38, 0.56, 1.12],
            if !game.has_loot(house) { [112,100,84] } else { GOLD });
    }
    for horse in game.horses_near(at, 95.0) {
        draw_horse(scene, horse.x, terrain::height(game.origin(), horse.x, horse.z), horse.z,
            (horse.id as f64 * 0.73).rem_euclid(std::f64::consts::TAU) as f32, 0.0);
    }
    if game.mounted.is_some() {
        draw_horse(scene, game.x, game.y, game.z, game.yaw, game.horse_stride);
    }
    for zombie in &game.zombies { draw_zombie(scene, zombie); }
    let z = game.train;
    for center in game.wagon_centers(at, 220.0) {
        draw_wagon(scene, center);
    }
    let teal = [50, 106, 105];
    for x in [-1.2, 1.2] {
        for dz in [-2.8, -1.6, 1.7, 2.9] {
            scene.cylinder([x,0.49,z+dz], 0.45, 0.42, 0, [48,49,47]);
            scene.cylinder([x * 1.19,0.49,z+dz], 0.19, 0.09, 0, [133,91,61]);
        }
    }
    scene.block([0.0,0.75,z-0.105], [2.95,DECK-0.75,8.71], [53,53,49]);
    for (start, end, height) in STEPS {
        scene.block([0.0,height-0.10,z+(start+end)*0.5], [1.4,0.10,end-start], GOLD);
    }
    for x in [-0.73, 0.73] {
        scene.block([x,0.0,z-5.62], [0.10,0.28,0.10], [65,63,52]);
        scene.block([x,0.25,z-4.7], [0.10,0.59,0.10], [65,63,52]);
    }
    scene.block([0.0,1.11,z+1.6], [2.63,0.25,4.4], [69,79,73]);
    scene.cylinder([0.0,2.1,z+1.54], 1.02, 4.55, 2, teal);
    for band in [0.0, 1.43, 2.85, 3.64] {
        scene.cylinder([0.0,2.1,z+band], 1.035, 0.11, 2, [52,72,70]);
    }
    scene.cylinder([0.0,2.10,z+3.84], 0.93, 0.15, 2, [54,63,61]);
    scene.cylinder([0.0,2.10,z+3.94], 0.71, 0.085, 2, [78,88,84]);
    scene.cylinder([0.0,2.71,z+3.96], 0.25, 0.23, 2, [117,91,57]);
    scene.cylinder([0.0,2.71,z+4.10], 0.18, 0.08, 2, [255,227,144]);
    scene.block([0.0,0.72,z+4.18], [2.97,0.45,0.20], [145,72,48]);
    for side in [-1.0, 1.0] {
        scene.block([side*1.14,1.15,z+0.67], [0.15,0.11,5.75], [126,93,60]);
        scene.block([side*1.36,0.47,z+2.18], [0.14,0.14,2.38], [137,108,76]);
        scene.block([side*1.36,0.47,z-2.24], [0.14,0.13,1.36], [137,108,76]);
        scene.cylinder([side*0.99,1.56,z+1.55], 0.11, 3.9, 2, [101,113,107]);
    }
    scene.block([0.0,DECK,z-0.72], [2.67,2.78,0.18], teal);
    for side in [-1.0, 1.0] {
        let x = side * 1.25;
        scene.block([x,DECK,z-1.95], [0.18,1.43,2.7], teal);
        scene.block([x,3.47,z-1.95], [0.18,0.42,2.7], teal);
        for dz in [-3.16, -0.75] {
            scene.block([x,2.54,z+dz], [0.18,0.93,0.29], teal);
        }
        scene.block([side*0.94,DECK,z-3.34], [0.79,2.78,0.20], teal);
    }
    scene.block([0.0,3.44,z-3.34], [1.10,0.45,0.20], teal);
    scene.block([0.0,3.89,z-1.95], [2.95,0.18,2.96], [42,56,59]);
    scene.block([0.0,4.07,z-1.95], [2.23,0.13,2.84], [50,65,66]);
    scene.block([0.0,4.20,z-1.95], [1.35,0.09,2.73], [58,72,74]);
    for side in [-1.0, 1.0] {
        scene.block([side*1.365,2.94,z-1.98], [0.065,0.08,2.18], [143,109,66]);
        scene.block([side*1.37,2.54,z-1.92], [0.07,0.87,0.085], teal);
        scene.block([side*1.35,1.77,z-2.09], [0.095,0.39,0.84], [65,124,117]);
    }
    scene.block([0.25,DECK,z-1.02], [0.62,0.89,0.48], [76,69,55]);
    scene.block([0.25,2.00,z-1.02], [0.34,0.15,0.24], GOLD);

    let bench_z = z + BENCH_Z;
    scene.block([BENCH_X,1.87,bench_z], [0.67,0.15,0.81], [168,112,63]);
    for dz in [-0.30, 0.30] {
        scene.block([BENCH_X,DECK,bench_z+dz], [0.25,0.76,0.13], [114,78,53]);
    }
    scene.block([BENCH_X,1.34,bench_z], [0.55,0.10,0.74], [118,79,48]);
    scene.block([BENCH_X,2.02,bench_z+0.09], [0.32,0.13,0.26], [90,103,103]);
    scene.block([BENCH_X+0.18,2.12,bench_z+0.09], [0.13,0.095,0.30], [71,88,92]);
    scene.block([BENCH_X-0.09,2.03,bench_z-0.24], [0.105,0.073,0.22], [142,111,73]);
    scene.cylinder([0.0,3.31,z+2.94], 0.29, 0.84, 1, [56,64,61]);
    scene.cylinder([0.0,3.76,z+2.94], 0.39, 0.18, 1, [59,64,60]);
    for x in [-1.34, 1.34] {
        scene.block([x * 1.03,1.39,z-1.95], [0.11,0.12,2.6], GOLD);
    }
    scene.block([0.0,0.81,z-4.7], [0.27,0.17,0.80], [64,63,58]);
    if !game.aboard && !game.dead() { draw_weapon(scene, game); }
}

fn draw_house_interior(scene: &mut Scene, house: House) {
    let (x, z) = (house.x, house.z);
    let wood = [132,90,59];
    let dark = [98,70,53];
    if scene.eye[1] < 2.86 && (scene.eye[0] - x).abs() < 3.2 && (scene.eye[2] - z).abs() < 3.2 {
        scene.face(&[[x-3.49,2.86,z-3.5],[x+3.49,2.86,z-3.5],
            [x+3.49,2.86,z+3.5],[x-3.49,2.86,z+3.5]], [110,81,62]);
        for dz in [-2.20, 0.0, 2.20] {
            Model::new(scene, [x,0.0,z+dz], 0.0, 0.0)
                .part([0.0,2.67,0.0], [6.9,0.20,0.16], dark);
        }
    }
    for i in -5..=5 {
        let color = if i % 2 == 0 { [138,101,70] } else { [152,112,79] };
        scene.flat(x + i as f32*0.58, 0.029, z, 0.568, 6.60, color);
    }
    for i in -3_i32..=3 {
        for j in -2_i32..=2 {
            let color = if i.abs() == 3 || j.abs() == 2 { [91,119,114] }
                else if (i+j)%2 == 0 { [152,96,70] } else { [184,139,86] };
            scene.flat(x-house.x.signum()*1.08+i as f32*0.23, 0.036, z+0.1+j as f32*0.30,
                0.229, 0.298, color);
        }
    }

    let [(tx, tz, tw, td), (cx, cz, cw, cd), (sx, sz, sw, sd)] = house.furniture();
    scene.block([tx,0.79,tz], [tw*2.0,0.12,td*2.0], wood);
    for a in [-1.0, 1.0] {
        for b in [-1.0, 1.0] {
            scene.block([tx+a*(tw-0.10),0.03,tz+b*(td-0.11)], [0.105,0.77,0.11], dark);
            scene.block([cx+a*(cw-0.075),0.03,cz+b*(cd-0.075)], [0.086,0.42,0.082], dark);
        }
    }
    scene.block([cx,0.45,cz], [cw*2.0,0.10,cd*2.0], wood);
    scene.block([cx,0.54,cz+cd-0.06], [cw*2.0,0.48,0.10], wood);
    scene.cylinder([tx+0.26,1.03,tz-0.09], 0.145, 0.22, 1, [174,145,101]);
    scene.cylinder([tx+0.26,1.16,tz-0.09], 0.096, 0.06, 1, [255,211,122]);
    scene.block([tx-0.35,0.91,tz+0.19], [0.27,0.045,0.22], [194,178,134]);

    for dz in [-sd+0.06, sd-0.06] {
        scene.block([sx,0.02,sz+dz], [sw*2.0,1.93,0.11], dark);
    }
    for y in [0.17, 0.68, 1.20, 1.87] {
        scene.block([sx,y,sz], [sw*2.0,0.085,sd*2.0], wood);
    }
    for (dz, color) in [(-0.74,[88,117,112]),(-0.55,[155,100,63]),(-0.35,[158,143,89])] {
        scene.block([sx,1.285,sz+dz], [0.26,0.33,0.15], color);
    }
    scene.block([sx,0.765,sz+0.27], [0.42,0.27,0.47], [139,102,71]);
    scene.cylinder([sx,0.86,sz-0.43], 0.13, 0.18, 1, [136,154,144]);
    scene.block([sx,0.255,sz-0.33], [0.48,0.35,0.71], [106,101,77]);
}

fn draw_wagon(scene: &mut Scene, z: f32) {
    for x in [-1.2, 1.2] {
        for offset in [-2.45, 2.45] {
            scene.cylinder([x,0.47,z+offset], 0.43, 0.44, 0, [48,49,47]);
        }
    }
    scene.block([0.0,0.70,z], [2.84,0.24,WAGON_LENGTH], [64,66,63]);
    for index in -6..=6 {
        let plank = if index % 2 == 0 { [151,102,65] } else { [128,86,59] };
        scene.block([0.0,0.94,z+index as f32*0.533], [2.84,DECK-0.94,0.52], plank);
    }
    for x in [-1.34, 1.34] {
        scene.block([x,0.97,z], [0.15,0.14,WAGON_LENGTH], [95,101,96]);
        for offset in [-3.3, 0.0, 3.3] {
            scene.block([x,DECK,z+offset], [0.12,0.19,0.15], [95,101,96]);
        }
    }
    scene.block([0.0,0.76,z], [0.25,0.16,WAGON_LENGTH+1.23], [64,63,58]);
}

struct Model<'a> {
    scene: &'a mut Scene,
    origin: Vertex,
    axes: [Vertex; 3],
    eye: Vertex,
}

impl<'a> Model<'a> {
    fn new(scene: &'a mut Scene, origin: Vertex, yaw: f32, pitch: f32) -> Self {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let axes = [[cy, 0.0, -sy], [-sy * sp, cp, -cy * sp], [sy * cp, sp, cy * cp]];
        let eye = axes.map(|axis| (0..3).map(|i| (scene.eye[i] - origin[i]) * axis[i]).sum());
        Self { scene, origin, axes, eye }
    }

    fn part(&mut self, [x, y, z]: Vertex, [width, height, depth]: Vertex, color: Color) {
        let [a, b] = [x - width * 0.5, x + width * 0.5];
        let [c, d] = [z - depth * 0.5, z + depth * 0.5];
        let t = y + height;
        let mut face = |vertices: [Vertex; 4]| {
            self.scene.face(&vertices.map(|p| std::array::from_fn(|i|
                self.origin[i] + (0..3).map(|j| self.axes[j][i] * p[j]).sum::<f32>()
            )), color);
        };
        if self.eye[1] > t { face([[a,t,c],[a,t,d],[b,t,d],[b,t,c]]); }
        if self.eye[1] < y { face([[a,y,c],[b,y,c],[b,y,d],[a,y,d]]); }
        if self.eye[0] < a { face([[a,y,c],[a,y,d],[a,t,d],[a,t,c]]); }
        if self.eye[0] > b { face([[b,y,c],[b,y,d],[b,t,d],[b,t,c]]); }
        if self.eye[2] < c { face([[a,y,c],[b,y,c],[b,t,c],[a,t,c]]); }
        if self.eye[2] > d { face([[a,y,d],[b,y,d],[b,t,d],[a,t,d]]); }
    }
}

fn draw_zombie(scene: &mut Scene, zombie: &Zombie) {
    let mut model = Model::new(scene, [zombie.x,zombie.y,zombie.z], zombie.yaw, 0.0);
    let coat = [98,91,67];
    let cloth = [57,69,66];
    let skin = [120,151,108];
    let step = zombie.stride.sin() * 0.20;
    for side in [-1.0, 1.0] {
        let swing = step * side;
        model.part([side*0.15,0.10,swing], [0.23,0.78,0.24], cloth);
        model.part([side*0.15,0.0,swing+0.07], [0.25,0.15,0.32], [66,55,47]);
        model.part([side*0.40,1.08,-swing], [0.17,0.45,0.24], coat);
        model.part([side*0.41,1.10,0.23-swing], [0.15,0.17,0.44], skin);
        model.part([side*0.11,1.86,0.226], [0.070,0.052,0.025], [244,177,76]);
    }
    model.part([0.0,0.80,0.0], [0.65,0.71,0.39], coat);
    model.part([0.0,0.81,0.006], [0.68,0.09,0.42], [64,53,43]);
    model.part([0.0,1.49,0.02], [0.19,0.16,0.21], skin);
    model.part([0.0,1.61,0.035], [0.44,0.43,0.37], skin);
    model.part([0.0,2.0,0.006], [0.46,0.09,0.35], [60,69,52]);
}

fn draw_weapon(scene: &mut Scene, game: &Game) {
    let mut model = Model::new(scene, [game.x,game.eye_height(),game.z], game.yaw, game.pitch);
    let mut part = |[x,y,z]: Vertex, size, color| model.part([x,y-0.07,z+0.12], size, color);
    let kick = game.shot_flash * 0.60;
    let metal = [85,101,108];
    let wood = [124,80,54];
    part([0.35,-0.41,0.46-kick], [0.18,0.19,0.43], wood);
    part([0.35,-0.25,0.58-kick], [0.22,0.16,0.50], metal);
    part([0.35,-0.21,0.92-kick], [0.075,0.08,0.37], [61,76,80]);
    part([0.35,-0.23,1.09-kick], [0.107,0.105,0.09], metal);
    part([0.35,-0.09,0.48-kick], [0.060,0.028,0.061], GOLD);
    part([0.35,-0.42,0.70-kick], [0.13,0.20,0.14], metal);
    if game.shot_flash > 0.0 {
        part([0.35,-0.24,1.18], [0.19,0.19,0.18], [255,201,88]);
        part([0.35,-0.19,1.27], [0.085,0.085,0.18], WHITE);
    }
}

fn draw_horse(scene: &mut Scene, x: f32, y: f32, z: f32, yaw: f32, stride: f32) {
    let mut model = Model::new(scene, [x,y,z], yaw, 0.0);
    let mut part = |at, size, color| model.part(at, size, color);

    let coat = [131,80,54];
    let mane = [64,49,38];
    for lx in [-0.30_f32, 0.30] {
        for lz in [-0.64_f32, 0.68] {
            let swing = stride * lx.signum() * lz.signum();
            let lift = swing.max(0.0);
            part([lx,0.12+lift,lz+swing], [0.19,1.08-lift,0.22], coat);
            part([lx,lift,lz+0.025+swing], [0.23,0.14,0.29], mane);
        }
    }
    part([0.0,0.98,0.0], [0.79,0.73,1.95], coat);
    part([0.0,1.35,0.67], [0.51,0.67,0.62], coat);
    part([0.0,1.62,0.86], [0.45,0.65,0.48], coat);
    part([0.0,1.97,1.20], [0.47,0.42,0.82], coat);
    part([0.0,1.96,1.57], [0.41,0.27,0.25], [109,70,53]);
    part([0.0,1.75,0.58], [0.33,0.48,0.22], mane);
    part([0.0,0.62,-1.01], [0.17,0.66,0.18], mane);
    part([0.0,1.65,-0.09], [0.95,0.11,0.66], [143,56,48]);
    part([0.0,1.75,-0.09], [0.55,0.13,0.56], mane);
    for lx in [-0.15, 0.15] {
        part([lx,2.33,1.01], [0.10,0.30,0.14], coat);
        part([lx.signum()*0.234,2.20,1.37], [0.025,0.06,0.09], mane);
    }
}

pub fn draw(dc: Handle, w: i32, h: i32, game: &Game, paused: bool) {
    let scene = Scene::new(game, w, h);
    let horizon = (h as f32 * 0.5 + scene.focal * scene.pitch_sin / scene.pitch_cos).clamp(0.0, h as f32) as i32;
    rect(dc, 0, 0, w, h, mix(SAND, [33,46,61], scene.darkness));
    for band in 0..20 {
        let top = horizon * band / 20;
        let bottom = horizon * (band + 1) / 20;
        let sky = mix([73,113,132], [247,194,132], band as f32 / 19.0);
        let sky = mix(sky, SAND, scene.storm * 0.8);
        rect(dc, 0, top, w, bottom - top, mix(sky, [19,28,44], scene.darkness));
    }
    let mut scene = scene;
    scenery(&mut scene, game);
    scene.paint(dc);
    hud(dc, w, h, game, paused);
}

pub(crate) fn hud(dc: Handle, w: i32, h: i32, game: &Game, paused: bool) {

    rect(dc, 16, 16, 238, 111, INK);
    label(dc, 29, 23, 23, WHITE, "Пыльный перегон");
    label(dc, 29, 53, 17, GOLD, &format!("Топливо  {:04.1} л", game.fuel));
    rect(dc, 29, 77, 211, 5, [68,67,61]);
    let fuel_width = (211.0 * (game.fuel / 28.0).clamp(0.0, 1.0)) as i32;
    rect(dc, 29, 77, fuel_width, 5, GOLD);
    label(dc, 29, 91, 16, WHITE, &format!("Путь  {:.2} км  |  {:.0} км/ч",
        game.distance() as f64 / 1000.0, game.speed * 3.6));

    rect(dc, 16, 135, 238, 105, INK);
    for (row, name, value, color) in [
        (0, "Сытость", game.hunger, [228,164,99]),
        (1, "Жажда", game.thirst, [119,192,209]),
        (2, "Здоровье", game.health, [212,116,100]),
    ] {
        let y = 141 + row * 22;
        label(dc, 29, y, 15, WHITE, name);
        rect(dc, 111, y + 7, 129, 5, [68,67,61]);
        rect(dc, 111, y + 7, (value * 1.29) as i32, 5, color);
    }
    label(dc, 29, 211, 15, WHITE, &format!("1  Еда ×{}    2  Вода ×{}", game.food, game.water));

    rect(dc, 16, 248, 238, 56, INK);
    label(dc, 29, 253, 15, WHITE, &format!("Доски {}   Металлолом {}", game.wood, game.metal));
    label(dc, 29, 275, 15, GOLD, &format!("Канистры {}   Вагоны {}", game.cans, game.wagons));

    if let Some(house) = game.next_house() {
        rect(dc, 16, 312, 238, 52, INK);
        let side = if house.x > 0.0 { "справа" } else { "слева" };
        let distance = house.z - game.train;
        let hint = if distance.abs() < 8.0 { format!("Рядом, {side}") } else {
            format!("{side} · {:.0} м {}", distance.abs(), if distance < 0.0 { "назад" } else { "" })
        };
        label(dc, 29, 317, 17, WHITE, house.kind().label());
        label(dc, 29, 339, 15, WHITE, &hint);
    }

    let meter_x = (w - 274).max(16);
    rect(dc, meter_x, 16, 258, 58, INK);
    let minutes = (360 + (game.day_clock / DAY_LENGTH * 1440.0) as u32) % 1440;
    let phase = if game.is_night() { "Ночь" } else if game.darkness() == 0.0 { "День" }
        else if game.day_clock > 120.0 { "Рассвет" } else { "Сумерки" };
    label(dc, meter_x + 13, 20, 17, WHITE,
        &format!("{phase} {}  ·  {:02}:{:02}", game.day, minutes / 60, minutes % 60));
    label(dc, meter_x + 13, 45, 16, GOLD, &format!("ЛКМ  ·  Патроны {}", game.ammo));
    if game.hurt_flash > 0.0 {
        let red = [189,73,55];
        rect(dc, 0, 0, w, 4, red);
        rect(dc, 0, h - 4, w, 4, red);
        rect(dc, 0, 0, 4, h, red);
        rect(dc, w - 4, 0, 4, h, red);
    }

    let storm = game.storm();
    let eta = game.storm_eta();
    if storm > 0.0 || eta < 14.0 {
        rect(dc, meter_x, 82, 258, 56, INK);
        let x = meter_x + 13;
        if storm > 0.0 {
            label(dc, x, 86, 18, GOLD, "Песчаная буря");
            label(dc, x, 111, 15, WHITE, if game.sheltered() { "Ты в укрытии" } else { "На улице быстрее растёт жажда" });
        } else {
            label(dc, x, 86, 18, GOLD, &format!("Буря через {:.0} с", eta.ceil()));
            label(dc, x, 111, 15, WHITE, "Кабина и дом укроют от ветра");
        }
    }
    let help = if game.aboard { "W  тяга     S  тормоз     E  выйти     Мышь  обзор" }
        else if game.mounted.is_some() { "WASD  верхом     E  спешиться     Мышь  обзор" }
        else { "WASD  ходьба     Space  прыжок     E  действие     Мышь  обзор" };
    rect(dc, 16, h - 53, w.saturating_sub(32), 37, INK);
    label(dc, 28, h - 47, 17, WHITE, help);
    if w >= 800 { label(dc, w - 226, h - 47, 17, WHITE, "R  заново   Esc  пауза"); }

    let action_hint = match game.action() {
        Some(Action::Drive) => "E — к управлению поездом",
        Some(Action::Craft) if game.wood >= WAGON_WOOD && game.metal >= WAGON_METAL =>
            "E — собрать грузовой вагон",
        Some(Action::Craft) => "Верстак  ·  Нужны 4 доски и 6 металлолома",
        Some(Action::Loot(site)) if site.kind() == SiteKind::WaterTower => "E — наполнить фляги",
        Some(Action::Loot(_)) => "E — обыскать ящик с припасами",
        Some(Action::Salvage(_)) => "Удерживай E, чтобы разобрать обломки вагона",
        Some(Action::Trade) if game.metal >= PUMP_PRICE => "E — обменять 3 металлолома на топливо",
        Some(Action::Trade) => "Топливный автомат  ·  Нужно 3 металлолома",
        Some(Action::Mount(_)) => "E — сесть на лошадь",
        Some(Action::Dismount) => "E — спешиться",
        None if !game.aboard && game.near_ladder() => "Войди через заднюю дверь кабины",
        None if !game.aboard && game.mounted.is_none() && game.near_train() && game.y < DECK =>
            "Ступени в кабину находятся позади локомотива",
        None if game.aboard && game.fuel <= 0.0 => "Бак пуст.  E — выйти и искать топливо",
        None if game.aboard && game.is_night() && game.speed < 1.0 && !game.zombies.is_empty() =>
            "Ночью стоящий поезд уязвим  ·  W — тронуться",
        None => "",
    };
    let hint = if paused { "Пауза  ·  Esc — продолжить   Q — выйти" }
        else if game.dead() { "Рейс окончен  ·  R — начать заново" }
        else if game.notice_time > 0.0 { game.notice.as_str() }
        else { action_hint };
    if !game.aboard && !paused {
        let aim = if game.hit_flash > 0.0 { GOLD } else { WHITE };
        rect(dc, w / 2 - 3, h / 2, 7, 1, aim);
        rect(dc, w / 2, h / 2 - 3, 1, 7, aim);
    }
    if !hint.is_empty() {
        let width = 24 + hint.chars().count() as i32 * 9;
        let x = ((w - width) / 2).max(16);
        rect(dc, x, h - 100, width, 34, INK);
        label(dc, x + 12, h - 95, 17, GOLD, hint);
        if game.salvage_progress > 0.0 && !paused {
            rect(dc, x, h - 69, (width as f32 * game.salvage_progress) as i32, 3, GOLD);
        }
    }
}



