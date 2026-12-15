use crate::{DeleteObject, FillRect, Handle, Point, Rect, SelectObject, wide};
use crate::terrain;
use crate::game::{Action, BENCH_X, BENCH_Z, DECK, Game, PUMP_PRICE, House, SiteKind, STEPS, Zombie, DAY_LENGTH, SHELTER_ENTRY, TRAIN_WIDTH_SCALE, WAGON_LENGTH};

use crate::route::{FORK_LENGTH, Lake, Route, Station, Tunnel, Wagon, Furniture};
use crate::ui::{self, Page, Ui};

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateSolidBrush(color: u32) -> Handle;
    fn SetTextColor(dc: Handle, color: u32) -> u32;
    fn SetBkMode(dc: Handle, mode: i32) -> i32;
    fn GetTextExtentPoint32W(dc: Handle, text: *const u16, count: i32, size: *mut Point) -> i32;
    fn TextOutW(dc: Handle, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn CreateFontW(height: i32, width: i32, escape: i32, orientation: i32,
        weight: i32, italic: u32, underline: u32, strike: u32, charset: u32,
        output: u32, clip: u32, quality: u32, pitch: u32, face: *const u16) -> Handle;
}

pub(crate) type Color = [u8; 3];
pub(crate) type Vertex = [f32; 3];
include!("design.rs");
const INK: Color = [16, 25, 34];
const WHITE: Color = [244, 247, 246];
const GOLD: Color = [255, 171, 90];

fn rgb([r, g, b]: Color) -> u32 { u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16) }

fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t) as u8)
}

pub(crate) fn rect(dc: Handle, x: i32, y: i32, w: i32, h: i32, color: Color) {
    if w<=0 || h<=0{return;}
    if color==INK && h>20 && w>70 {tile(dc,x,y,w,h,9,color);return;}
    unsafe {
        let brush = CreateSolidBrush(rgb(color));
        FillRect(dc, &Rect { left: x, top: y, right: x + w, bottom: y + h }, brush);
        DeleteObject(brush);
    }
}

fn with_font<T>(dc: Handle, size: i32, draw: impl FnOnce() -> T) -> T {
    unsafe {
        let font = CreateFontW(-size, 0, 0, 0, if size>=26{800}else if size<15{500}else{600}, 0, 0, 0, 1, 0, 0, 4, 0, wide("Segoe UI").as_ptr());
        let old = SelectObject(dc, font);
        let result = draw();
        SelectObject(dc, old);
        DeleteObject(font);
        result
    }
}

pub(crate) fn label(dc: Handle, x: i32, y: i32, size: i32, color: Color, text: &str) {
    let text = wide(text);
    with_font(dc, size, || unsafe {
        SetTextColor(dc, rgb(color));
        SetBkMode(dc, 1);
        TextOutW(dc, x, y, text.as_ptr(), (text.len() - 1) as i32);
    });
}

pub(crate) fn label_width(dc: Handle, size: i32, text: &str) -> i32 {
    let text = wide(text);
    with_font(dc, size, || unsafe {
        let mut size = Point::default();
        GetTextExtentPoint32W(dc, text.as_ptr(), (text.len() - 1) as i32, &mut size);
        size.x
    })
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct DrawVertex {
    pub position: Vertex,
    pub normal: Vertex,
    pub color: [f32; 4],
}

impl DrawVertex {
    pub(crate) fn new(position: Vertex, normal: Vertex, [r, g, b]: Color) -> Self {
        Self { position, normal, color: [f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 0.0] }
    }
}

pub(crate) struct Scene {
    pub(crate) eye: Vertex,
    pub(crate) angles: [f32; 4],
    pub(crate) focal: f32,
    track_transform: Option<(f32, f32, f32, f32, f32)>,
    furniture_transform: Option<(Vertex, [Vertex; 3])>,
    emissive: bool,
    pub(crate) vertices: Vec<DrawVertex>,
    pub(crate) panes: Vec<[DrawVertex;6]>,
}

// Clip the four upright edges without changing the collision envelope.
fn chamfered_box(eye: Vertex, [x,y,z]: Vertex, [w,h,d]: Vertex,
    mut emit: impl FnMut(&[Vertex], f32)) -> bool {
    if w.min(h).min(d)<0.075 || w.max(d)>3. || (eye[0]-x).abs().max((eye[2]-z).abs())>19. {
        return false;
    }
    let (a,b,c,e) = (x-w*0.5,x+w*0.5,z-d*0.5,z+d*0.5);
    let r = (w.min(d)*0.15).min(0.055);
    let bottom = [[a+r,y,c],[b-r,y,c],[b,y,c+r],[b,y,e-r],
                  [b-r,y,e],[a+r,y,e],[a,y,e-r],[a,y,c+r]];
    let top = bottom.map(|[u,v,t]| [u,v+h,t]);
    if eye[1]>y+h { emit(&top,0.12); }
    if eye[1]<y { emit(&bottom,-0.18); }
    for i in 0..8 {
        let j = (i+1)%8;
        let [u,_,v] = bottom[i];
        if (eye[0]-u)*(bottom[j][2]-v) > (eye[2]-v)*(bottom[j][0]-u) {
            emit(&[bottom[i],bottom[j],top[j],top[i]], if i%2==1 {0.06} else {0.});
        }
    }
    true
}

impl Scene {
    pub(crate) fn new(game: &Game, w: u32, h: u32, vertices: Vec<DrawVertex>) -> Self {
        let blend=(game.road.board/0.94).clamp(0.,1.);
        let blend=blend*blend*(3.-2.*blend);
        let start=game.road.start;
        let (sin, cos) = (game.yaw+(start[3]-game.yaw)*blend).sin_cos();
        let (pitch_sin, pitch_cos) = (game.pitch+(start[4]-game.pitch)*blend).sin_cos();
        let eye = if let Some(eye) = game.edit_camera() { eye } else if game.aboard && game.cab {
            let (s,c)=game.track_yaw(game.train).sin_cos();
            [game.train_x()+1.08*c-2.37*s,3.22,game.train-2.37*c-1.08*s]
        } else if game.aboard {
            let enclosure = game.tunnel_near(game.train, 16.0).map_or(0.0, |tunnel| {
                ((game.train - tunnel.start + 16.0).min(tunnel.end() + 16.0 - game.train) / 9.0)
                    .clamp(0.0, 1.0)
            });
            let radius = 18.0 - 10.0 * enclosure;
            let x = game.train_x() - sin * pitch_cos * radius;
            let y = 3.0 - pitch_sin * radius;
            let z = game.train - cos * pitch_cos * radius;
            [x + (x.clamp(-3.85, 3.85) - x) * enclosure,
                y + (y.clamp(1.0, 4.65) - y) * enclosure, z]
        } else {
            [game.x, game.eye_height(), game.z]
        };
        Self {
            eye: if blend>0. && game.aboard{
                let (s,c)=game.track_yaw(game.train).sin_cos();
                let seat=[game.train_x()+1.08*c-2.37*s,3.22,game.train-2.37*c-1.08*s];
                let t=(blend*1.6).min(1.);let end=(1.-blend*2.7).max(0.);
                std::array::from_fn(|i|seat[i]+(start[i]-seat[i])*t+(eye[i]-seat[i])*end+if i==1{0.12*(t*3.14).sin()}else{0.})
            }else{eye}, angles: [sin, cos, pitch_sin, pitch_cos],
            focal: (h as f32 * 0.83).min(w as f32 * 0.95),
            track_transform: None, furniture_transform: None, emissive: false, vertices, panes:Vec::new(),
        }
    }

    fn with_furniture(&mut self, pose: crate::route::FurniturePose, draw: impl FnOnce(&mut Scene)) {
        let eye = self.eye;
        let axes = pose.axes();
        let delta: Vertex = std::array::from_fn(|i| eye[i] - pose.center[i]);
        self.eye = axes.map(|axis| (0..3).map(|i| delta[i] * axis[i]).sum());
        self.furniture_transform = Some((pose.center, axes));
        draw(self);
        self.furniture_transform = None;
        self.eye = eye;
    }

    fn on_track(&mut self, x: f32, z: f32, yaw: f32, width_scale: f32, draw: impl FnOnce(&mut Scene)) {
        let eye = self.eye;
        let (sin, cos) = yaw.sin_cos();
        let dx = eye[0] - x;
        let dz = eye[2] - z;
        self.eye = [(dx*cos - dz*sin) / width_scale, eye[1], dx*sin + dz*cos];
        self.track_transform = Some((x,z,sin,cos,width_scale));
        draw(self);
        self.track_transform = None;
        self.eye = eye;
    }

    fn face(&mut self, vertices: &[Vertex], color: Color) {
        let a = std::array::from_fn::<_, 3, _>(|i| vertices[1][i] - vertices[0][i]);
        let b = std::array::from_fn::<_, 3, _>(|i| vertices[2][i] - vertices[0][i]);
        let mut normal = [a[1]*b[2] - a[2]*b[1], a[2]*b[0] - a[0]*b[2], a[0]*b[1] - a[1]*b[0]];
        if (0..3).map(|i| normal[i] * (self.eye[i] - vertices[0][i])).sum::<f32>() < 0.0 {
            normal = normal.map(|value| -value);
        }
        let rotate = |axes: [Vertex; 3], local: Vertex| -> Vertex {
            std::array::from_fn(|axis| (0..3).map(|i| axes[i][axis] * local[i]).sum())
        };
        let transform = |local: Vertex| {
            let [x, y, z] = if let Some((center, axes)) = self.furniture_transform {
                let rotated = rotate(axes, local);
                std::array::from_fn(|axis| center[axis] + rotated[axis])
            } else { local };
            match self.track_transform {
                Some((cx, cz, sin, cos, width)) => [cx + x*width*cos + z*sin, y, cz - x*width*sin + z*cos],
                None => [x, y, z],
            }
        };
        if let Some((_, axes)) = self.furniture_transform { normal = rotate(axes, normal); }
        if let Some((_, _, sin, cos, width)) = self.track_transform {
            let [x, y, z] = normal;
            normal = [x/width*cos + z*sin, y, -x/width*sin + z*cos];
        }
        for edge in 1..vertices.len()-1 {
            let triangle = [vertices[0], vertices[edge], vertices[edge+1]].map(transform);
            self.vertices.extend(triangle.map(|position| {
                let mut vertex = DrawVertex::new(position, normal, color);
                if self.emissive { vertex.color[3] = 2.0; }
                else if self.track_transform.is_some_and(|t| t.4==TRAIN_WIDTH_SCALE) { vertex.color[3] = -3.0; }
                vertex
            }));
        }
    }

    fn blood_face(&mut self, vertices: &[Vertex]) {
        let start = self.vertices.len();
        self.face(vertices, [76, 12, 14]);
        for vertex in &mut self.vertices[start..] { vertex.color[3] = 4.0; }
    }

    fn block(&mut self, [x, y, z]: Vertex, [w, h, d]: Vertex, color: Color) {
        if chamfered_box(self.eye,[x,y,z],[w,h,d],|points,shade| {
            self.face(points,mix(color,if shade<0. {INK} else {WHITE},shade.abs()));
        }) { return; }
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

}

fn draw_tunnel(scene: &mut Scene, tunnel: Tunnel, blocked: bool) {
    let w = Tunnel::HALF_WIDTH;
    for end in [tunnel.start,tunnel.end()] {
        for s in [-1.,1.] {
            for i in 0..7 {
                let width = if i==0 || i==6 { 1.03 } else { 0.81 };
                scene.block([s*(w+width*0.5),i as f32*0.54,end],[width,0.526,0.86],[106,89,76]);
            }
        }
        scene.block([0.,6.46,end],[0.88,0.74,0.86],[166,137,100]);
    }
    let profile = [(-w, -0.5), (-w, 3.75), (-3.82, 5.10), (-2.15, 6.05),
        (0.0, 6.45), (2.15, 6.05), (3.82, 5.10), (w, 3.75), (w, -0.5)];
    let outer = |(x, y): (f32, f32)| (x * 1.14, y + 0.62 * f32::from(y > 0.0));
    let rock_vertex = |x, z| [x, tunnel.mountain_height(x, z), z];
    let rock_light = [157, 116, 84];
    let rock_dark = [134, 97, 74];
    let slices = |z| {
        let width = tunnel.mountain_width(z);
        [-width, -(width + 5.35) * 0.5, -5.35, -4.35, -2.45, 0.0,
            2.45, 4.35, 5.35, (width + 5.35) * 0.5, width]
    };
    for row in 0..26 {
        let z = tunnel.start + row as f32 * 6.0;
        let a = slices(z);
        let b = slices(z + 6.0);
        for column in 0..a.len() - 1 {
            let left = rock_vertex(a[column], z);
            let right = rock_vertex(a[column + 1], z);
            let rear_left = rock_vertex(b[column], z + 6.0);
            let rear_right = rock_vertex(b[column + 1], z + 6.0);
            let shade = ((row * 7 + column * 13) % 18) as u8;
            scene.face(&[left, right, rear_right], rock_light.map(|channel| channel + shade));
            scene.face(&[left, rear_right, rear_left], rock_dark.map(|channel| channel + shade));
        }
    }
    for z in [tunnel.start, tunnel.end()] {
        let width = tunnel.mountain_width(z);
        for side in [-1.0, 1.0] {
            let shoulder = outer((w * side, 3.75));
            let flank = (shoulder.0 + side * width) * 0.5;
            scene.face(&[[shoulder.0, -0.02, z], rock_vertex(shoulder.0, z),
                rock_vertex(flank, z), [flank, -0.02, z]], rock_dark);
            scene.face(&[[flank, -0.02, z], rock_vertex(flank, z), [width * side, -0.02, z]], rock_light);
        }
    }
    let band = |scene: &mut Scene, a: (f32, f32), b: (f32, f32), start, end, color| {
        scene.face(&[[a.0, a.1, start], [b.0, b.1, start],
            [b.0, b.1, end], [a.0, a.1, end]], color);
    };
    for (index, edge) in profile.windows(2).enumerate() {
        let [a, b] = [edge[0], edge[1]];
        let [c, d] = [outer(a), outer(b)];
        band(scene, c, d, tunnel.start, tunnel.end(), [116, 95, 78]);
        for z in [tunnel.start, tunnel.end()] {
            scene.face(&[[a.0, a.1, z], [b.0, b.1, z], [d.0, d.1, z], [c.0, c.1, z]], [130, 112, 93]);
            if c.0 != d.0 {
                scene.face(&[[c.0, c.1, z], [d.0, d.1, z],
                    rock_vertex(d.0, z), rock_vertex(c.0, z)], rock_light);
            }
        }
        for section in 0..13 {
            let z = tunnel.start + section as f32 * 12.0;
            let tone = ((section * 13 + index * 7) % 18) as u8;
            band(scene, a, b, z, z + 12.0, [100 + tone, 98 + tone, 91 + tone]);
            let inset = |(x, y): (f32, f32)| (x * 0.955, y - 0.18);
            let [ia, ib] = [inset(a), inset(b)];
            band(scene, ia, ib, z, z + 0.36, [135, 127, 114]);
            for rib_z in [z, z + 0.36] {
                scene.face(&[[a.0, a.1, rib_z], [b.0, b.1, rib_z],
                    [ib.0, ib.1, rib_z], [ia.0, ia.1, rib_z]], [108, 99, 87]);
            }
        }
    }
    for index in 0..6 {
        let z = tunnel.start + 13.0 + index as f32 * 24.0;
        scene.block([-3.95, 3.24, z], [0.18, 0.80, 0.17], [54, 45, 37]);
        scene.block([-3.92, 3.15, z], [0.39, 0.18, 0.65], [77, 65, 50]);
        scene.block([-3.92, 3.06, z], [0.24, 0.06, 0.42], [46, 48, 47]);
    }
    for z in [tunnel.start - 0.16, tunnel.end() + 0.16] {
        scene.block([0.0, 6.16, z], [2.28, 0.52, 0.22], [83, 67, 48]);
        for index in -3..=3 {
            scene.block([index as f32 * 0.28, 6.23, z], [0.13, 0.30, 0.245],
                if index % 2 == 0 { [211, 157, 71] } else { [53, 49, 42] });
        }
    }
    if blocked {
        let z = tunnel.blockage();
        for (x, dz, w, h, color) in [
            (-1.1, 0.0, 1.30, 0.86, [139, 125, 103]), (0.2, 0.25, 1.65, 1.35, [153, 135, 108]),
            (1.25, -0.15, 0.90, 0.61, [118, 106, 90]), (-0.55, 0.68, 0.82, 1.07, [99, 93, 82]),
        ] {
            scene.face(&[[x-w*0.5, 0.0, z+dz-0.8], [x+w*0.5, 0.0, z+dz-0.6],
                [x+w*0.21, h, z+dz], [x-w*0.34, h*0.7, z+dz-0.2]], color);
            scene.face(&[[x+w*0.5, 0.0, z+dz-0.6], [x+w*0.48, 0.0, z+dz+0.38],
                [x+w*0.21, h, z+dz]], color.map(|value| value - 17));
            scene.face(&[[x-w*0.5, 0.0, z+dz-0.8], [x-w*0.34, h*0.7, z+dz-0.2],
                [x+w*0.21, h, z+dz], [x-w*0.14, 0.0, z+dz+0.76]], color.map(|value| value + 11));
            scene.face(&[[x-w*0.14, 0.0, z+dz+0.76], [x+w*0.21, h, z+dz],
                [x+w*0.48, 0.0, z+dz+0.38]], color);
        }
        scene.on_track(0.0, z, 0.33, TRAIN_WIDTH_SCALE, |scene| scene.block([0.0, 0.30, -0.35], [3.15, 0.25, 0.29], [95, 66, 45]));
        scene.on_track(0.0, z, -0.29, TRAIN_WIDTH_SCALE, |scene| scene.block([-0.16, 0.72, 0.44], [2.53, 0.23, 0.22], [107, 75, 52]));
    }
}

include!("landmarks.rs");
fn draw_lake(scene: &mut Scene, lake: Lake,game:&Game) {
    let shore = |step: i32, radius: f32, y| {
        let angle = step as f32 * std::f32::consts::TAU / 48.0;
        let irregular = 1.0 + 0.035 * (angle * 5.0).sin() + 0.018 * (angle * 9.0).cos();
        [Lake::X + angle.cos() * Lake::WIDTH * radius * irregular, y,
            lake.z + angle.sin() * Lake::LENGTH * radius * irregular]
    };
    for step in 0..48 {
        scene.face(&[shore(step, 1.0, 0.035), shore(step + 1, 1.0, 0.035),
            shore(step + 1, 1.17, 0.016), shore(step, 1.17, 0.016)], [137, 110, 75]);
        let start = scene.vertices.len();
        for ring in 0..24 {
            let a = ring as f32/24.;
            let b = (ring+1) as f32/24.;
            let points = [shore(step,a,0.064),shore(step,b,0.064),
                shore(step+1,b,0.064),shore(step+1,a,0.064)];
            scene.face(&points[..if ring==0 {3} else {4}], [67,116,105]);
        }
        if game.biome(lake.z)==4 {
            let broken=game.road.field.hole==Some(game.origin()+lake.z.round() as i64);
            for v in &mut scene.vertices[start..]{
                if broken && lake.depth(v.position[0],v.position[2])<0.68{v.color[3]=3.;}
                else{v.color=[0.58,0.78,0.84,0.];}
            }
        }else{for vertex in &mut scene.vertices[start..] { vertex.color[3] = 3.0; }}
    }
    for step in [4, 5, 6, 12, 14, 18, 19, 24, 27, 31, 32, 40, 42, 43] {
        let [x, _, z] = shore(step, 1.04, 0.0);
        for reed in -2..=2 {
            let dx = reed as f32 * 0.17;
            let height = 0.53 + 0.33 * (step as f32 + dx * 5.0).sin().abs();
            scene.face(&[[x + dx - 0.05, 0.02, z], [x + dx + 0.05, 0.02, z + dx],
                [x + dx * 1.8, height, z + dx * 1.4]], [108, 117, 68]);
        }
    }
    for i in 0..24 {
        let [x,_,z] = shore(i*2,1.025,0.);
        let h = 0.21+(i%4) as f32*0.11;
        for side in [-1.,1.] {
            scene.face(&[[x-0.058,0.,z],[x+0.058,0.,z],[x+side*0.18,h,z+side*0.15]],[137,136,68]);
        }
    }
    scene.block([-3.8, 0.0, lake.z], [0.15, 1.65, 0.15], [104, 76, 49]);
    scene.block([-3.8, 1.1, lake.z], [0.12, 0.45, 0.83], [83, 121, 105]);
}

include!("school.rs");

fn draw_signal_village(scene: &mut Scene, x: f32, z: f32, found: bool) {
    scene.on_track(x,z,0.,1.,school);
    for (i, (dx, dz)) in [(-13.,-5.),(-9.,-6.),(-5.,-3.),(-3.,-2.),(0.,-3.),(2.,1.),(7.,-2.),
        (9.,0.),(10.,5.),(6.,8.),(-4.,7.),(-8.,7.),(-13.,4.),(4.,-7.),(11.,8.)].into_iter().enumerate() {
        let p = [x+dx, 0.026, z+dz];
        let radius = 0.29 + (i % 5) as f32 * 0.19;
        for side in 0..7 {
            let edge = |n: usize| {
                let a = n as f32 * std::f32::consts::TAU / 7.0;
                let r = radius * (0.75 + ((n % 7 * 7 + i) % 5) as f32 * 0.12);
                [p[0] + a.cos()*r, p[1], p[2] + a.sin()*r*0.63]
            };
            scene.blood_face(&[p, edge(side), edge(side + 1)]);
        }
    }
    scene.block([x,0.0,z-1.0], [1.05,0.72,0.82], [99,73,48]);
    for dx in [-0.074,0.074] {
        scene.cylinder([x+dx,0.851,z-1.],0.057,0.023,1,[161,157,127]);
        scene.cylinder([x+dx,0.868,z-1.],0.021,0.015,1,[43,43,42]);
    }
    scene.block([x,0.72,z-1.0], [0.34,0.12,0.28], [45,49,46]);
    scene.emissive = true;
    scene.block([x+0.1,0.84,z-1.0], [0.05,0.015,0.05], if found { [119,151,136] } else { GOLD });
    scene.emissive = false;
}

fn landscape(scene: &mut Scene, game: &Game, distance: f32) {
    use terrain::{Row, STEP, roll};
    let [x,_,z] = scene.eye;
    let (cx,cz) = ((x/STEP).floor() as i32,(z/STEP).floor() as i32);
    let radius = ((if distance>270. {distance+2.*STEP}else{distance.min(216.)})/STEP).ceil() as i32;
    let sites: Vec<_> = game.houses_near(z,130.).collect();
    let mut row = Row::new(game,cz-radius);
    for j in cz-radius..cz+radius {
        let next = Row::new(game,j+1);
        // Keep the walkable strip, stair landings and settlement footprints clear.
        if (row.z-game.bridge(row.z)).abs()>50. && (row.z-z).abs()<110. && game.tunnel_near(row.z,5.).is_none()
            && !sites.iter().any(|h| (h.z-row.z).abs()<7.)
            && !game.signal_village().is_some_and(|(_,v)| (v-row.z).abs()<30.) {
            let fork=game.fork_at(row.z);
            for s in [-1,1] {
                let chance=roll(game.loot_seed^456,s,row.index);
                let region=game.biome(row.z);
                if chance>0.15+row.scrub*0.52 && region!=1 { continue; }
                let route=if s<0 {Route::Water} else {Route::Story};
                let rail=if fork.enabled(game.dense_forks_through) {fork.track_x(row.z,route)} else {0.};
                let px=rail+s as f32*(7.5+roll(game.loot_seed^812,s,row.index)*9.);
                if Lake::near(game.origin(),row.z,17.).is_some_and(|l|l.depth(px,row.z)<1.25)
                    || (fork.station().z-row.z).abs()<9. {continue;}
                let h=0.45+roll(game.loot_seed^472,s,row.index);
                if region==1 || region==4 || region==3 {
                    woodland(scene,px,0.,row.z,h,region);
                } else if chance<0.09 {
                    let mut cactus=Model::new(scene,[px,0.,row.z],h*2.,0.);
                    let green=[77,109,75];
                    cactus.limb([0.,0.,0.],[0.,1.92*h,0.],[0.155,0.155],[0.108,0.108],green);
                    for side in [-1.,1.] {
                        let y=(0.89+0.19*side)*h;
                        let bend=[side*0.39,y+0.1,0.];
                        cactus.limb([0.,y,0.],bend,[0.095,0.095],[0.086,0.086],green);
                        cactus.limb(bend,[side*0.39,y+0.52*h,0.],[0.085,0.085],[0.059,0.059],green);
                    }
                } else {
                    for k in 0..9 {
                        let (u,v)=(k as f32*2.4+h).sin_cos();
                        scene.face(&[[px-v*0.09,0.,row.z+u*0.09],[px+v*0.09,0.,row.z-u*0.09],
                            [px+u*h*0.53,h*(0.29+v*0.14),row.z+v*h*0.53]],[164,140,75]);
                    }
                }
            }
        }
        let width = ((radius*radius-(j-cz)*(j-cz)) as f32).sqrt().ceil() as i32;
        let mut a = row.vertex(cx-width);
        let mut b = next.vertex(cx-width);
        for i in cx-width..cx+width {
            let c = next.vertex(i+1);
            let d = row.vertex(i+1);
            if a[1]+b[1]+c[1]+d[1]!=0. {
                let start = scene.vertices.len();
                let tone = mix([205,151,96],[161,89,61],row.rock);
                scene.face(&[a,b,d],tone);
                scene.face(&[b,c,d],tone);
                for v in &mut scene.vertices[start..] { v.color[3] = -1.-row.rock; }
                let chance = roll(game.loot_seed^987,i,row.index);
                if ((a[2]-game.bridge(a[2])).abs()>50. || a[0].abs()>88.) && (a[0]-x).abs()<95. && (a[2]-z).abs()<95. && a[1]>0.1
                    && chance<0.035+row.scrub*0.13 {
                    let h = 0.39+roll(game.loot_seed^42,i,row.index)*0.77;
                    let region=game.biome(a[2]);
                    if region==1 || region==3 || (region==4 && a[1]<19.) {
                        woodland(scene,a[0],a[1],a[2],h,region);
                    } else if chance<0.038 {
                        let mut rock = Model::new(scene,a,h*8.,0.);
                        rock.limb([0.,-0.42,0.],[0.12,h*0.62,0.],[h,h*0.81],[h*0.63,h*0.42],[126,85,62]);
                    } else {
                        for k in 0..7 {
                            let (u,v) = (k as f32*2.4+h).sin_cos();
                            scene.face(&[[a[0]-v*0.14,a[1]-0.11,a[2]+u*0.14],
                                [a[0]+v*0.14,a[1]-0.11,a[2]-u*0.14],
                                [a[0]+u*h,a[1]+h*(0.6+0.29*v),a[2]+v*h]],[120,122,69]);
                        }
                    }
                }
            }
            a=d; b=c;
        }
        row=next;
    }
}

pub(crate) fn scenery(scene: &mut Scene, game: &Game, distance: f32) {
    let at = scene.eye[2];
    if let Some((x, z)) = game.signal_village() && (z - at).abs() < distance {
        draw_signal_village(scene, x, z, game.signal_stage == 3);
    }
    let section = (at / 4.0).floor() as i32;
    let forks: Vec<_> = game.forks_near(at, distance + 20.0).collect();
    let sections = (distance / 4.0).ceil() as i32;
    for i in section - sections - 1..section + sections + 2 {
        let z = i as f32 * 4.0;
        let start = z - 2.0;
        let end = z + 2.0;
        let fork = forks.iter().find(|fork| fork.start < end && fork.start + FORK_LENGTH > start);
        let nearby = (z - at).abs() < 67.0;
        if let Some(fork) = fork {
            let path = |route| (fork.track_x(start, route), fork.track_x(end, route));
            if fork.story {
                let (a,b)=path(Route::Story);
                draw_track(scene,a,b,start,nearby,0.);
                continue;
            }
            let (left_a,left_b)=path(Route::Water);
            let (right_a,right_b)=path(Route::Depot);
            draw_track(scene, left_a, left_b, start, nearby, 0.0);
            if (right_a - left_a).max(right_b - left_b) > 0.22 {
                draw_track(scene, right_a, right_b, start, nearby, 0.011);
            }
        } else {
            draw_track(scene, 0.0, 0.0, start, nearby, 0.0);
        }
    }
    for fork in forks {
        if fork.story {continue;}
        scene.block([-3.0,0.0,fork.start-7.0], [0.20,1.88,0.20], [83,69,55]);
        scene.block([-3.0,1.27,fork.start-7.0], [1.32,0.55,0.14], [136,97,57]);
        let indicator = match game.chosen_route(fork) {
            Route::Water => [108,190,204], Route::Depot => GOLD,
            Route::Straight => [215,217,187], Route::Story => [192,104,83],
        };
        scene.block([-3.0,1.45,fork.start-7.09], [0.90,0.17,0.08], indicator);
    }
    for station in game.stations_near(at, distance) {
        draw_station(scene, station, game.station_open(station), game.station_has_cache(station));
    }
    if let Some(tunnel) = game.tunnel_near(at, distance) {
        draw_tunnel(scene, tunnel, game.tunnel_blocked(tunnel));
    }
    if let Some(lake) = Lake::near(game.origin(), at, distance) {
        draw_lake(scene, lake,game);
    }

    landscape(scene, game, distance);
    for house in game.houses_near(at, distance) {
        let (x, z) = (house.x, house.z);
        match house.kind() {
            SiteKind::WaterTower => {
                let blue = [68,113,119];
                let mut tower = Model::new(scene,[x,0.,z],0.,0.);
                tower.limb([0.,5.32,0.],[0.,6.15,0.],[1.78,1.78],[0.14,0.14],[140,69,46]);
                for s in [-1.,1.] {
                    for side in [-1.,1.] {
                        tower.limb([side*0.88,0.34,s*0.98],[-side*0.88,3.24,s*0.98],[0.085,0.085],[0.085,0.085],[89,64,47]);
                    }
                }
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
                for dz in [-2.91,-1.23,0.49,2.78] {
                    scene.block([x+x.signum()*1.35,0.33,z+dz],[0.27,2.41,0.14],[79,65,56]);
                }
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
        let trim = if house.id % 3 == 0 { [51,100,98] } else { [104,58,43] };
        scene.block([door-x.signum()*0.43,2.4,z],[1.22,0.12,2.93],trim);
        for s in [-1.,1.] {
            scene.block([door-x.signum()*0.21,2.06,z+s*1.16],[0.61,0.36,0.12],trim);
            scene.block([x,2.79,z+s*3.48],[6.68,0.17,0.17],trim);
            scene.block([x,0.08,z+s*3.48],[6.68,0.21,0.19],[96,77,64]);
            if (at-z).abs()<58. {
                for side in [-1.,1.] {
                    let sx = x+side*1.29;
                    scene.block([sx,1.04,z+s*3.51],[0.64,1.12,0.093],trim);
                    for i in 0..6 {
                        scene.block([sx,1.11+i as f32*0.17,z+s*3.57],[0.55,0.09,0.066],mix(trim,WHITE,0.15));
                    }
                }
            }
        }
        let chimney = x+x.signum()*1.84;
        scene.block([chimney,3.19,z-2.],[0.53,1.38,0.56],[127,73,53]);
        scene.block([chimney,4.52,z-2.],[0.67,0.14,0.69],[82,64,54]);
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
        if house.in_signal_village() {
            let face_x = door - x.signum() * 0.153;
            for (offset, top, end, width) in [
                (1.25, 1.58, 0.10, 0.105), (1.43, 1.51, 0.43, 0.075),
                (1.52, 1.37, 0.22, 0.038), (-1.44, 1.02, 0.08, 0.085),
            ] {
                let at = z + offset;
                scene.blood_face(&[[face_x,top,at-width], [face_x,top+0.09,at+width],
                    [face_x,end+0.20,at+width*0.41], [face_x,end,at-width*0.12]]);
            }
        }
        let plank = [117,88,60];
        let side = x.signum();
        scene.block([door-side*0.70,0.017,z], [1.32,0.10,2.0], plank);
        scene.block([door-side*0.61,2.35,z], [1.42,0.10,2.43], [119,79,61]);
        for dz in [-0.99,0.99] {
            scene.block([door-side*1.02,0.02,z+dz], [0.115,2.37,0.115], plank);
            scene.block([door,0.03,z+dz*0.91], [0.39,2.14,0.11], plank);
        }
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
            draw_house_interior(scene, house, game);
        }
        if game.has_loot(house) {
            for dx in [-0.39,0.39] {
                scene.block([x+dx,0.03,z],[0.086,0.66,0.94],[58,61,57]);
            }
            scene.block([x,0.0,z], [1.08,0.55,0.86], [123,83,56]);
            scene.block([x,0.55,z], [1.14,0.13,0.91], [153,112,66]);
            scene.block([x,0.34,z-0.44], [0.21,0.16,0.04], GOLD);
        }
        if let Some((px, pz)) = house.pump() {
            let frame = [153,63,42];
            scene.cylinder([px,2.17,pz],0.26,0.17,2,[193,140,75]);
            scene.cylinder([px,2.17,pz],0.208,0.19,2,[243,214,155]);
            scene.block([px,0.48,pz],[1.01,0.18,0.75],[221,183,124]);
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
        draw_horse(scene, horse.x, terrain::height(game, horse.x, horse.z), horse.z,
            (horse.id as f64 * 0.73).rem_euclid(std::f64::consts::TAU) as f32, 0.0);
    }
    if game.mounted.is_some() {
        draw_horse(scene, game.x, game.y, game.z, game.yaw, game.horse_stride);
    }
    for zombie in &game.zombies { draw_zombie(scene, zombie); }
    for (z, wagon, index) in game.wagon_centers(at, distance) {
        let span=game.gangway(z,index);
        scene.on_track(span.x,span.z,span.yaw,1.,|scene| draw_gangway(scene,span.length,index==0));
        scene.on_track(game.track_x(z), z, game.track_yaw(z), TRAIN_WIDTH_SCALE, |scene| {
            let pane_start=scene.panes.len();
            let start=scene.vertices.len();
            draw_wagon(scene,wagon,if wagon==Wagon::Spotlight {game.spotlight().is_some()} else {game.lit()},game.trim);
            car_details(scene,game,wagon,index);
            fittings(scene,game,index,wagon);
            if wagon==Wagon::Greenhouse { garden_model(scene,game.crops.get(&index).copied()); }
            if game.lit() {
                scene.emissive=true;
                for s in [-1.,1.] {scene.block([s*1.38,1.12,-3.35],[0.12,0.18,0.12],[255,182,77]);}
                scene.emissive=false;
            }
            for furniture in Furniture::ALL.into_iter().filter(|&item| game.has_wagon_furniture(index, item)) {
                let pose = game.furniture_edit.filter(|&(at, item, _)| at == index && item == furniture)
                    .map_or_else(|| game.furniture_pose(index, furniture), |(_, _, pose)| pose);
                scene.with_furniture(pose, |scene| draw_placeable(scene, furniture));
            }
            let sway=(game.motion_time*4.4+index as f32*1.31).sin()*game.speed*0.00092;
            let (s,c)=game.track_yaw(z).sin_cos();
            for v in scene.vertices[start..].iter_mut().chain(scene.panes[pane_start..].iter_mut().flatten()) {
                let dx=(v.position[1]-0.94).max(0.)*sway;
                v.position[0]+=dx*c;
                v.position[2]-=dx*s;
            }
        });
    }
    scene.on_track(game.train_x(), game.train, game.track_yaw(game.train), TRAIN_WIDTH_SCALE, |scene|draw_locomotive(scene,game));
    journey_scenery(scene,game,distance);
    wayside(scene,game);
    landmarks(scene,game,distance);
    road_world(scene,game);
    if !game.aboard && !game.dead() && game.furniture_edit.is_none() && !game.road.field.driving {
        let f=&game.road.field;
        if f.reach>0.{
            let v=(f.reach*std::f32::consts::PI/0.46).sin();
            let mut arm=Model::new(scene,[game.x,game.eye_height(),game.z],game.yaw,game.pitch);
            let palm=[0.26-v*0.21,-0.5+v*0.38,0.35+v*0.38];
            arm.limb([0.42,-0.58,0.18],palm,[0.105,0.11],[0.068,0.064],if f.snow>0.35{[173,185,173]}else if f.mud>0.35{BROWN}else{[69,93,76]});
            arm.limb(palm,[palm[0],palm[1]+0.03,palm[2]+0.17],[0.064,0.061],[0.058,0.04],[195,138,98]);
        }else{draw_weapon(scene,game);}
    }
}

include!("road_art.rs");
include!("journey_render.rs");
include!("rail_details.rs");
fn draw_gangway(scene:&mut Scene,length:f32,first:bool) {
    use crate::game::WALK_HALF as w;
    let iron=[57,66,65];
    let brass=[196,136,54];
    let half=length*0.5;
    scene.block([0.,DECK-0.155,0.],[2.*w,0.144,length],iron);
    let count=(length/0.23).ceil() as i32;
    let pitch=length/count as f32;
    for i in 0..count {
        let z=(i as f32+0.5)*pitch-half;
        scene.block([0.,DECK-0.04,z],[2.*w-0.11,0.04,pitch-0.012],
            if i==0 || i==count-1 {brass} else {[137,99,66]});
    }
    for s in [-1.,1.] {
        let x=s*(w-0.044);
        let rail=|scene:&mut Scene,a:f32,b:f32| {
            for z in [a+0.04,b-0.04] {
                scene.block([x,DECK,z],[0.076,1.04,0.078],iron);
            }
            for y in [0.46,1.02] {
                scene.block([x,DECK+y,(a+b)*0.5],[0.082,0.068,b-a],
                    if y>1. {brass} else {iron});
            }
        };
        if first {
            rail(scene,-half,-0.65);
            rail(scene,0.65,half);
            for (i,y) in [0.84,0.56,0.28].into_iter().enumerate() {
                let step=s*(w+0.24+i as f32*0.48);
                scene.block([step,y-0.09,0.],[0.48,0.09,1.30],iron);
                scene.block([step+s*0.215,y-0.045,0.],[0.05,0.05,1.30],brass);
            }
        } else { rail(scene,-half,half); }
    }
}

fn draw_locomotive(scene: &mut Scene, game:&Game) {
    let z = 0.0;
    let teal = livery(game.paint,[27,86,82]);
    cab_panel(scene,game);
    cab_changes(scene,game);
    windscreen(scene,game);
    let brass = [193,134,64];
    let iron = [44,48,50];
    scene.cylinder([0.,2.1,3.98],0.44,0.08,2,iron);
    scene.cylinder([0.,2.1,4.04],0.23,0.06,2,brass);
    scene.cylinder([0.,2.1,4.08],0.14,0.04,2,iron);
    for i in 0..12 {
        let (s,c) = (i as f32 * std::f32::consts::TAU/12.).sin_cos();
        scene.block([0.81*c,2.065+0.81*s,3.93],[0.07,0.07,0.06],brass);
    }
    for s in [-1.,1.] {
        scene.block([1.36*s,2.39,-1.95],[0.13,0.1,2.74],brass);
        scene.block([1.35*s,2.49,-1.96],[0.09,1.03,0.092],iron);
        scene.block([1.36*s,1.61,-1.95],[0.075,0.56,1.18],iron);
        for j in -2..=2 {
            scene.block([1.405*s,1.69,-1.95+j as f32*0.19],[0.04,0.39,0.056],brass);
        }
        scene.cylinder([s*1.14,1.03,4.32],0.18,0.26,2,iron);
        scene.cylinder([s*1.14,1.03,4.47],0.15,0.05,2,brass);
        scene.cylinder([s*1.09,2.18,1.47],0.043,4.12,2,brass);
        for dz in [-0.46,0.91,2.26,3.47] {
            scene.block([s*1.04,2.125,dz],[0.20,0.11,0.075],iron);
        }
    }
    for dz in [-2.94,-1.96,-0.98] {
        scene.block([0.,4.28,dz],[1.41,0.06,0.10],brass);
    }
    for x in [-1.2, 1.2] {
        let angle=game.wheel_distance/0.45+if x>0. {0.}else{std::f32::consts::FRAC_PI_2};
        let (sy,cz)=angle.sin_cos();
        let pin=|axle:f32| [x*1.26,0.49+sy*0.245,axle+cz*0.245];
        let mut gear=Model::new(scene,[0.;3],0.,0.);
        gear.limb(pin(-2.8),pin(2.9),[0.052,0.068],[0.052,0.068],[171,146,101]);
        let slide=1.7+cz*0.245+(3.24-(sy*0.245).powi(2)).sqrt();
        gear.limb([x*1.32,pin(1.7)[1],pin(1.7)[2]],[x*1.32,0.49,slide],[0.056;2],[0.045;2],[130,138,130]);
        scene.block([x*1.32,0.405,slide],[0.12,0.17,0.22],iron);
        for dz in [-2.8, -1.6, 1.7, 2.9] {
            scene.cylinder(pin(dz),0.087,0.21,0,brass);
            scene.cylinder([x,0.49,z+dz], 0.45, 0.42, 0, [48,49,47]);
            scene.cylinder([x*1.14,0.49,z+dz], 0.38, 0.06, 0, [94,66,51]);
            scene.cylinder([x*1.19,0.49,z+dz], 0.16, 0.09, 0, [143,109,66]);
            for spoke in 0..6 {
                let (s,c) = (angle+spoke as f32 * std::f32::consts::TAU / 6.0).sin_cos();
                let mut wheel = Model::new(scene, [x*1.19,0.49,z+dz], 0.0, 0.0);
                wheel.limb([0.0,s*0.115,c*0.115], [0.0,s*0.33,c*0.33],
                    [0.025,0.031], [0.024,0.027], [144,99,66]);
            }
        }
    }
    scene.block([0.0,0.75,z-0.105], [2.95,DECK-0.75,8.71], [53,53,49]);
    if game.wagons.is_empty() {
    for (start, end, height) in STEPS {
        scene.block([0.0,height-0.10,z+(start+end)*0.5], [1.4,0.10,end-start], GOLD);
    }
    for x in [-0.73, 0.73] {
        scene.block([x,0.0,z-5.62], [0.10,0.28,0.10], [65,63,52]);
        scene.block([x,0.25,z-4.7], [0.10,0.59,0.10], [65,63,52]);
    }
    }
    scene.block([0.0,1.11,z+1.6], [2.63,0.25,4.4], [69,79,73]);
    scene.cylinder([0.0,2.1,z+1.54], 1.02, 4.55, 2, teal);
    for band in [0.0, 1.43, 2.85, 3.64] {
        scene.cylinder([0.0,2.1,z+band], 1.044, 0.066, 2, brass);
    }
    scene.cylinder([0.0,2.10,z+3.84], 0.93, 0.15, 2, [54,63,61]);
    scene.cylinder([0.0,2.10,z+3.94], 0.71, 0.085, 2, [78,88,84]);
    scene.cylinder([0.0,2.71,z+3.96], 0.25, 0.23, 2, [117,91,57]);
    scene.emissive = true;
    scene.cylinder([0.0,2.71,z+4.10], 0.18, 0.08, 2, [255,227,144]);
    scene.emissive = false;
    scene.block([0.0,0.72,z+4.18], [2.97,0.45,0.20], [145,72,48]);
    for i in -5..=5 {
        let x = i as f32 * 0.20;
        scene.face(&[[x*1.18-0.059,0.37,z+4.68],[x*1.18+0.059,0.37,z+4.68],
            [x+0.047,0.92,z+4.25],[x-0.047,0.92,z+4.25]], [119,80,54]);
    }
    scene.block([0.0,0.35,z+4.66], [2.50,0.062,0.073], [103,82,61]);
    for side in [-1.0, 1.0] {
        scene.block([side*1.14,1.15,z+0.67], [0.15,0.11,5.75], [126,93,60]);


        scene.cylinder([side*0.99,1.56,z+1.55], 0.11, 3.9, 2, [101,113,107]);
    }
    scene.block([0.0,DECK,z-0.72], [2.67,1.43,0.18], teal);
    scene.block([0.,2.54,-0.72],[0.81,1.35,0.18],teal);
    scene.block([0.,3.68,-0.72],[2.67,0.21,0.18],teal);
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
    scene.cylinder([0.0,3.21,z+2.94], 0.35, 0.30, 1, [68,83,78]);
    let mut chimney = Model::new(scene, [0.0,0.0,z+2.94], 0.0, 0.0);
    chimney.limb([0.0,3.27,0.0], [0.0,3.95,0.0], [0.23,0.23], [0.37,0.37], [62,72,70]);
    scene.cylinder([0.0,3.91,z+2.94], 0.39, 0.10, 1, [92,96,81]);
    scene.cylinder([0.0,3.968,z+2.94], 0.28, 0.029, 1, [39,43,41]);
    for dz in [0.60, 1.44] {
        scene.cylinder([0.0,3.12,z+dz], 0.24, 0.26, 1, [129,99,61]);
        scene.cylinder([0.0,3.27,z+dz], 0.20, 0.08, 1, [161,123,73]);
    }
    for x in [-1.34, 1.34] {
        scene.block([x * 1.03,1.39,z-1.95], [0.11,0.12,2.6], GOLD);
    }
    scene.block([0.0,0.81,z-4.7], [0.27,0.17,0.80], [64,63,58]);
    scene.block([0.83,2.01,-1.05], [0.48,0.28,0.30], [73,85,79]);
    scene.block([0.83,2.09,-1.21], [0.29,0.09,0.02], [100,167,155]);
    scene.block([0.80,4.14,-2.61], [0.062,0.86,0.062], [87,93,85]);
}

fn draw_track(scene: &mut Scene, a: f32, b: f32, z: f32, nearby: bool, height: f32) {
    let strip = |scene: &mut Scene, offset: f32, width: f32, y: f32, color| {
        let half = width * 0.5 * TRAIN_WIDTH_SCALE;
        scene.face(&[[a+offset-half,y,z],[b+offset-half,y,z+4.0],
            [b+offset+half,y,z+4.0],[a+offset+half,y,z]], color);
    };
    strip(scene, 0.0, 4.60, 0.012+height, [154,109,75]);
    let yaw = (b-a).atan2(4.0);
    for step in [0.5, 1.5, 2.5, 3.5] {
        let x = a + (b-a) * step / 4.0;
        if nearby {
            if (scene.eye[2]-z).abs()<27. {
                let mut tie = Model::new(scene,[x,height,z+step],yaw,0.);
                for s in [-1.,1.] {
                    let rail = s*1.12*TRAIN_WIDTH_SCALE;
                    tie.part([rail,0.109,0.],[0.43,0.027,0.235],[66,65,58]);
                    for dx in [-0.163,0.163] {
                        tie.part([rail+dx,0.136,0.],[0.067,0.043,0.076],[147,115,81]);
                    }
                }
            }
            Model::new(scene, [x,height,z+step], yaw, 0.0)
                .part([0.0,0.02,0.0], [3.34 * TRAIN_WIDTH_SCALE,0.089,0.27], [106,73,55]);
        } else {
            scene.flat(x, 0.045+height, z+step, 3.34 * TRAIN_WIDTH_SCALE, 0.26, [88,59,49]);
        }
    }
    for x in [-1.12 * TRAIN_WIDTH_SCALE, 1.12 * TRAIN_WIDTH_SCALE] {
        if nearby {
            for edge in [-0.059 * TRAIN_WIDTH_SCALE, 0.059 * TRAIN_WIDTH_SCALE] {
                let y = 0.255 + height;
                scene.face(&[[a+x+edge,0.12+height,z],[b+x+edge,0.12+height,z+4.0],
                    [b+x+edge,y,z+4.0],[a+x+edge,y,z]], [98,100,95]);
            }
        }
        strip(scene, x, 0.14, (if nearby { 0.26 } else { 0.14 }) + height, [136,144,141]);
    }
}

fn draw_station(scene: &mut Scene, station: Station, open: bool, cache: bool) {
    let (x, z) = (station.x, station.z);
    let half_x = Station::WIDTH * 0.5;
    let half_z = Station::LENGTH * 0.5;
    let gate_x = x - half_x;
    let siding = [127,82,57];
    scene.block([x,4.43,z],[3.57,0.71,7.63],[57,76,76]);
    scene.block([x,5.14,z],[3.88,0.16,7.94],[83,98,94]);
    for i in -3..=3 {
        scene.block([x,4.54,z+i as f32],[3.62,0.48,0.81],[144,170,155]);
    }
    let iron = [93,98,89];
    scene.flat(x, 0.035, z, Station::WIDTH, Station::LENGTH, [105,91,76]);
    for sign in [-1.0, 1.0] {
        scene.block([x,0.0,z+sign*half_z], [9.18,4.15,0.36], siding);
        scene.block([gate_x,0.0,z+sign*3.4], [0.36,4.15,4.48], siding);
        scene.block([gate_x-0.15,0.0,z+sign*1.25], [0.25,3.56,0.19], iron);
    }
    scene.block([gate_x,3.02,z], [0.36,1.13,2.65], siding);
    scene.block([x+half_x,0.0,z], [0.36,4.15,11.0], siding);
    scene.block([x,4.15,z], [9.66,0.26,11.70], [89,103,97]);
    if scene.eye[1]<4.14 {
        scene.face(&[[x-half_x,4.14,z-half_z],[x+half_x,4.14,z-half_z],
            [x+half_x,4.14,z+half_z],[x-half_x,4.14,z+half_z]], iron);
    }
    for dz in [-4.7, -2.35, 0.0, 2.35, 4.7] {
        scene.block([x,4.41,z+dz], [9.40,0.07,0.12], [109,120,108]);
    }
    if open {
        scene.block([gate_x-0.055,3.00,z], [0.27,0.24,2.30], iron);
        scene.block([gate_x+0.9,3.88,z], [0.24,0.18,0.88], [236,207,129]);
    } else {
        for i in 0..11 {
            scene.block([gate_x-0.045,i as f32*0.275,z], [0.27,0.269,2.31], iron);
        }
    }
    let (gx, gz) = station.generator();
    scene.block([gx,0.0,gz], [1.48,0.21,0.92], [78,74,63]);
    scene.block([gx,0.21,gz], [1.27,0.82,0.72], [149,118,69]);
    scene.block([gx,0.67,gz-0.38], [0.76,0.24,0.068], iron);
    scene.block([gx-0.27,0.74,gz-0.425], [0.13,0.10,0.03],
        if open { [116,214,124] } else { [177,81,55] });
    scene.block([(gx+gate_x)*0.5,0.046,gz], [(gate_x-gx).abs(),0.05,0.12], [57,55,49]);
    for dz in [-3.6, 3.6] {
        scene.block([x+3.17,0.03,z+dz], [1.19,1.12,1.18], [130,94,58]);
    }
    if cache {
        scene.block([x,0.05,z], [1.7,0.73,1.19], [132,107,59]);
        scene.block([x,0.78,z], [1.79,0.11,1.25], GOLD);
    }
}

fn draw_house_interior(scene: &mut Scene, house: House, game: &Game) {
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

    let [(tx,tz,tw,td), (cx,cz,cw,cd), (sx,sz,sw,sd), (wx,wz,ww,wd)] = house.furniture();
    if game.house_furniture(house, 0) {
        furniture_table(scene, tx, 0.03, tz, tw, td);
        for a in [-1.0, 1.0] {
            for b in [-1.0, 1.0] {
                scene.block([cx+a*(cw-0.075),0.03,cz+b*(cd-0.075)], [0.086,0.42,0.082], dark);
            }
        }
        scene.block([cx,0.45,cz], [cw*2.0,0.10,cd*2.0], wood);
        scene.block([cx,0.54,cz+cd-0.06], [cw*2.0,0.48,0.10], wood);
        scene.cylinder([tx+0.26,1.03,tz-0.09], 0.145, 0.22, 1, [174,145,101]);
        scene.cylinder([tx+0.26,1.16,tz-0.09], 0.096, 0.06, 1, [255,211,122]);
        scene.block([tx-0.35,0.94,tz+0.19], [0.27,0.045,0.22], [194,178,134]);
    }
    if game.house_furniture(house, 2) {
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
    if game.house_furniture(house, 3) {
        furniture_cupboard(scene, wx, 0.03, wz, ww, wd);
    }
}

fn furniture_table(scene: &mut Scene, x: f32, y: f32, z: f32, w: f32, d: f32) {
    for i in -2..=2 {
        scene.block([x,y+0.77,z+i as f32*d*0.4],[w*2.,0.10,d*0.393],
            if i%2==0 { [152,91,49] } else { [133,77,44] });
    }
    scene.block([x,y+0.49,z+d*0.69],[w*1.52,0.19,0.11],[103,58,36]);
    scene.block([x,y+0.55,z+d*0.69+0.068],[0.19,0.044,0.055],GOLD);
    scene.block([x,y+0.65,z], [w*1.72,0.13,d*1.57], [115,79,53]);
    for a in [-1.0, 1.0] {
        for b in [-1.0, 1.0] {
            scene.block([x+a*(w-0.1),y,z+b*(d-0.10)], [0.108,0.70,0.107], [99,69,50]);
        }
    }
}

fn furniture_cupboard(scene: &mut Scene, x: f32, y: f32, z: f32, w: f32, d: f32) {
    scene.block([x,y,z], [w*1.85,0.15,d*1.83], [83,64,49]);
    scene.block([x,y+0.15,z], [w*2.0,1.73,d*2.0], [111,79,55]);
    scene.block([x,y+1.88,z], [w*2.08,0.10,d*2.10], [142,101,65]);
    for sign in [-1.0, 1.0] {
        scene.block([x+sign*w*0.49,y+0.29,z+d], [w*0.88,1.46,0.07], [130,93,61]);
        for dy in [0.39,1.09] {
            scene.block([x+sign*w*0.49,y+dy,z+d+0.04],[w*0.64,0.56,0.038],[77,97,87]);
        }
        scene.block([x+sign*w*0.18,y+0.95,z+d+0.07], [0.062,0.075,0.056], GOLD);
    }
}

fn draw_placeable(scene: &mut Scene, furniture: Furniture) {
    let y = -furniture.half_size()[1];
    match furniture {
        Furniture::Table => furniture_table(scene, 0.0, y, 0.0, 0.53, 0.42),
        Furniture::Cupboard => furniture_cupboard(scene, 0.0, y, 0.0, 0.38, 0.48),
        Furniture::Chair => {
            for x in [-0.18, 0.18] {
                scene.block([x,y,0.17], [0.09,0.46,0.09], [103,70,44]);
                scene.block([x,y,-0.17], [0.09,0.90,0.09], [103,70,44]);
            }
            scene.block([0.0,y+0.44,0.0], [0.50,0.085,0.48], [160,115,73]);
            scene.block([0.,y+0.52,0.02],[0.45,0.051,0.38],[124,51,39]);
            for x in [-0.079,0.079] {
                scene.block([x,y+0.52,-0.18],[0.043,0.19,0.05],[88,52,36]);
            }
            scene.block([0.0,y+0.70,-0.18], [0.48,0.19,0.09], [151,105,66]);
        }
        Furniture::Chest => {
            scene.block([0.0,y,0.0], [0.54,0.39,0.65], [121,84,54]);
            scene.block([0.0,y+0.39,0.0], [0.56,0.09,0.67], [161,116,75]);
            for x in [-0.18, 0.18] {
                scene.block([x,y+0.39,0.],[0.07,0.105,0.69],[69,78,75]);
                scene.block([x,y+0.05,0.329], [0.07,0.37,0.022], [82,86,80]);
            }
            scene.block([0.0,y+0.26,0.333], [0.12,0.15,0.021], GOLD);
        }
    }
}

fn carriage_roof(scene: &mut Scene, eave: f32, half: f32) {
    // A continuous arched skin with a timber liner and standing seams.
    let point = |i: i32, z: f32, lift: f32| {
        let t = i as f32 / 5.;
        [1.49*t, eave + 0.32*(1.-t*t) + lift, z]
    };
    for i in -5..5 {
        let panel = |a,b,h| [point(i,a,h),point(i+1,a,h),point(i+1,b,h),point(i,b,h)];
        scene.face(&panel(-half,half,0.),[62,73,75]);
        scene.face(&panel(-half,half,-0.09),[117,88,61]);
        for z in [-half,half] {
            scene.face(&[point(i,z,0.),point(i+1,z,0.),point(i+1,z,-0.09),point(i,z,-0.09)],[45,52,54]);
        }
        if scene.eye[2].abs()<45. {
            for j in -2..=2 {
                let z = j as f32 * half * 0.41;
                scene.face(&panel(z-0.031,z+0.031,0.013),[105,114,109]);
            }
        }
    }
    for s in [-1.,1.] {
        scene.block([s*1.46,eave-0.11,0.],[0.085,0.13,half*2.],[41,48,48]);
    }
}

fn wagon_chassis(scene: &mut Scene, kind: Wagon, trim: Color) {
    let iron = [49,52,52];
    let detail = scene.eye[2].abs()<36.;
    let (entry, width) = kind.entry();
    scene.block([0.,0.87,0.],[2.78,0.09,WAGON_LENGTH],iron);
    scene.block([0.,0.71,0.],[0.29,0.19,WAGON_LENGTH+1.23],iron);
    for i in -8..=8 {
        let tone = [124,92,66].map(|v| v + ((i+8)*7%19) as u8);
        let pitch = WAGON_LENGTH/17.;
        scene.block([0.,0.96,i as f32*pitch],[2.77,DECK-0.96,pitch-0.009],tone);
    }
    for s in [-1.,1.] {
        scene.block([0.,0.69,s*3.39],[2.86,0.32,0.18],iron);
        scene.block([0.,0.663,s*3.86],[0.43,0.24,0.31],[78,64,53]);
        scene.block([s*1.36,0.72,0.],[0.105,0.35,WAGON_LENGTH],iron);
        for y in [0.72,1.005] {
            scene.block([s*1.36,y,0.],[0.19,0.055,WAGON_LENGTH],trim);
        }
        for end in [-1.,1.] {
            let z = end*2.22;
            for offset in [-0.46,0.46] {
                let wheel = z+offset;
                scene.cylinder([s*1.12,0.58,wheel],0.32,0.19,0,[52,54,55]);
                if detail {
                    scene.cylinder([s*1.03,0.58,wheel],0.351,0.042,0,[100,101,96]);
                    scene.cylinder([s*1.22,0.58,wheel],0.265,0.029,0,[80,75,68]);
                    scene.cylinder([s*1.31,0.58,wheel],0.107,0.20,0,iron);
                    scene.block([s*1.405,0.475,wheel],[0.13,0.207,0.196],[91,82,69]);
                }
            }
            scene.block([s*1.33,0.608,z],[0.135,0.117,1.32],iron);
            if detail {
                for j in 0..4 {
                    scene.block([s*1.34,0.56-j as f32*0.047,z],[0.115,0.04,0.72-j as f32*0.105],[95,89,78]);
                }
                scene.block([s*1.346,0.39,z],[0.139,0.27,0.11],iron);
            }
        }
        if detail {
            for i in -5..=5 {
                scene.block([s*1.422,0.868,i as f32*0.64],[0.027,0.047,0.048],[144,129,105]);
            }
        }
        let edge = entry+s*(width-0.065);
        scene.face(&[[1.39,0.95,edge],[2.85,0.246,edge],[2.85,0.131,edge],[1.39,0.827,edge]],iron);
    }
    for (x,y) in [(2.62,0.28),(2.14,0.56),(1.66,0.84)] {
        scene.block([x,y-0.085,entry],[0.48,0.085,width*2.],[99,86,71]);
        scene.block([x+0.224,y-0.08,entry],[0.04,0.083,width*2.],[207,149,62]);
    }
}

fn draw_wagon(scene: &mut Scene, kind: Wagon, lamp_on: bool, paint:u8) {
    let detail = scene.eye[2].abs()<36.;
    let trim = match kind {
        Wagon::Power=>[210,168,75],Wagon::Greenhouse=>[80,130,77],
        Wagon::Water => [100,166,171], Wagon::Workshop => [196,118,54],
        Wagon::Cargo => [157,70,42], Wagon::Shelter => [204,171,107],
        Wagon::Spotlight => [178,167,122], Wagon::Flatbed => [136,86,59],
    };
    let trim=livery(paint,trim);
    wagon_chassis(scene,kind,trim);
    match kind {
        Wagon::Power=>generator_model(scene),Wagon::Greenhouse => {},
        Wagon::Flatbed => {
            for s in [-1.,1.] {
                for i in -3..=3 {
                    let z = i as f32*0.94;
                    if s>0. && z>2.5 { continue; }
                    scene.block([s*1.41,0.87,z],[0.137,0.29,0.18],[83,73,62]);
                    scene.block([s*1.41,1.16,z],[0.107,0.036,0.142],[39,40,37]);
                }
            }
        }
        Wagon::Water => {
            for s in [-1.,1.] {
                scene.cylinder([0.,2.22,s*2.31],0.81,0.096,2,[69,115,126]);
                scene.cylinder([0.,2.22,s*2.368],0.67,0.05,2,[62,104,111]);
                for dz in [-1.76,1.76] {
                    scene.block([s*0.85,DECK,dz],[0.14,0.85,0.15],[69,78,76]);
                }
                scene.cylinder([s*0.256,2.13,-2.433],0.032,2.01,1,[60,69,67]);
            }
            for i in 0..6 {
                scene.block([0.,1.33+i as f32*0.315,-2.433],[0.56,0.042,0.057],[122,130,115]);
            }
            scene.cylinder([0.,3.15,0.],0.35,0.22,1,[52,78,79]);
            scene.cylinder([0.,3.29,0.],0.39,0.075,1,trim);
            scene.block([0.0,1.11,0.0], [1.92,0.30,4.8], [72,92,95]);
            scene.cylinder([0.0,2.22,0.0], 0.91, 4.6, 2, livery(paint,[74,131,144]));
            for dz in [-1.76, 1.76] {
                scene.cylinder([0.0,2.22,dz], 0.94, 0.15, 2, [135,158,150]);
            }
            for x in [-1.10, 1.10] {
                scene.block([x,1.42,0.0], [0.27,0.26,0.22], GOLD);
            }
        }
        Wagon::Shelter | Wagon::Cargo => {
            let cargo = kind == Wagon::Cargo;
            let extra_headroom = if cargo { 0.0 } else { 0.45 };
            let entry = if cargo { 0.62 } else { SHELTER_ENTRY };
            let wall = livery(paint,if cargo { [147,97,57] } else { [84,123,111] });
            let edge = if cargo { [115,78,50] } else { [55,91,85] };
            for x in [-1.30, 1.30] {
                for side in [-1.0, 1.0] {
                    let z = side * (entry + 2.84) * 0.5;
                    let length = 2.84 - entry;
                    if cargo {
                        scene.block([x,DECK,z], [0.17,2.18,length], wall);
                    } else {
                        scene.block([x,DECK,z], [0.17,1.10,length], wall);
                        scene.block([x,2.94,z], [0.17,0.80,length], wall);
                        for offset in [-1.0, 1.0] {
                            scene.block([x,2.21,z + offset * (length * 0.5 - 0.19)], [0.17,0.73,0.38], wall);
                            scene.block([x,2.19,z + offset * 0.54], [0.225,0.77,0.09], edge);
                        }
                        for y in [2.18, 2.91] {
                            scene.block([x,y,z], [0.23,0.08,1.16], [162,136,95]);
                        }
                        scene.block([x,2.22,z], [0.20,0.70,0.065], edge);
                    }
                }
                if x < 0.0 {
                    scene.block([x,DECK,0.0], [0.17,2.18 + extra_headroom,entry*2.0], wall);
                } else {
                    scene.block([x,3.0,0.0], [0.19,0.28 + extra_headroom,entry*2.0], edge);
                }
                for z in [-2.84, -entry - 0.04, entry + 0.04, 2.84] {
                    scene.block([x*1.02,DECK,z], [0.18,2.20 + extra_headroom,0.13], edge);
                }
                for z in [-1.7, 1.7] {
                    if !cargo { continue; }
                    scene.block([x*1.07,2.48,z], [0.025,0.12,1.49], edge);
                }
            }
            let eave = 3.36+extra_headroom;
            carriage_roof(scene,eave,3.06);
            for end in [-1.,1.] {
                let z = end*2.85;
                let top = |x: f32| [x,eave+0.24-0.32*(x/1.49).powi(2),z];
                for i in -5..5 {
                    let a = i as f32*0.27;
                    let b = a+0.27;
                    scene.face(&[[a,eave-0.16,z],[b,eave-0.16,z],top(b),top(a)],wall);
                }
                scene.block([0.,eave-0.17,z],[2.76,0.11,0.135],edge);
            }
            for s in [-1.,1.] {
                let x = s*1.395;
                scene.block([x,3.14+extra_headroom,0.],[0.056,0.089,5.78],trim);
                for end in [-1.,1.] {
                    let z = end*(entry+2.84)*0.5;
                    if detail {
                        for i in 1..if cargo {13} else {7} {
                            scene.block([x,DECK+i as f32*0.164,z],[0.023,0.015,2.84-entry],edge);
                        }
                    }
                    if cargo {
                        let a = end*(entry+0.09);
                        let b = end*2.76;
                        scene.face(&[[s*1.419,1.17,a],[s*1.419,1.34,a],
                            [s*1.419,3.22,b],[s*1.419,3.05,b]],[68,61,51]);
                    } else {
                        scene.block([x,2.09,z],[0.092,0.087,1.34],trim);
                        scene.block([x,2.97,z],[0.12,0.095,1.39],edge);
                        scene.block([x,2.72,z],[0.039,0.036,1.12],edge);
                    }
                }
            }
            if cargo {
                for z in [-2.24, 2.24] {
                    for side in [-1.,1.] {
                        let x=side*0.835;
                        scene.block([x,DECK,z],[0.58,0.58,1.07],[122,81,48]);
                        scene.block([x,1.69,z],[0.61,0.08,1.12],[159,110,66]);
                        scene.block([x,1.77,z],[0.52,0.41,0.82],[117,91,65]);
                        for d in [-0.32,0.32] {
                            scene.block([x,1.76,z+d],[0.535,0.44,0.047],[69,72,65]);
                        }
                    }
                }
            } else {
                for z in [-2.81, 2.81] {
                    for s in [-1.,1.] {
                        scene.block([s*0.90,DECK,z],[0.78,2.62,0.17],wall);
                        scene.block([s*0.53,DECK,z],[0.08,2.18,0.22],edge);
                    }
                    scene.block([0.,DECK+2.18,z],[1.08,0.44,0.17],wall);
                    scene.block([0.,DECK+2.13,z],[1.15,0.08,0.23],trim);
                }
                for side in [-1.0, 1.0] {
                    for (x, y) in [(1.52, 0.82), (2.74, 0.24)] {
                        scene.block([x,y,side*0.88], [0.10,0.94,0.11], edge);
                    }
                    let z = side * 0.88;
                    scene.face(&[[1.48,1.67,z], [2.78,1.08,z], [2.78,1.17,z], [1.48,1.76,z]], edge);
                }
                for z in [-2.41, -0.91] {
                    scene.block([0.75,DECK,z], [0.60,0.26,0.12], [96,72,48]);
                }
                scene.block([0.75,DECK+0.26,-1.66], [0.67,0.12,1.74], [162,136,92]);
                scene.block([0.75,DECK+0.37,-1.34],[0.684,0.079,1.04],[97,61,44]);
                for z in [-1.73,-1.64] {
                    scene.block([0.75,DECK+0.448,z],[0.68,0.008,0.04],[192,163,111]);
                }
                for z in [-1.68,1.68] {
                    scene.cylinder([0.,3.71,z],0.22,0.12,1,[90,73,52]);
                    scene.emissive=lamp_on;
                    scene.cylinder([0.,3.616,z],0.15,0.10,1,if lamp_on {[242,206,142]} else {[81,77,64]});
                    scene.emissive=false;
                }
                scene.block([0.75,DECK+0.38,-2.28], [0.49,0.11,0.37], [207,188,144]);
            }
        }
        Wagon::Workshop => {
            for y in [1.22,1.49] {
                scene.block([0.,y,0.43],[1.36,0.235,0.06],trim);
                scene.block([0.,y+0.09,0.48],[0.37,0.051,0.06],[47,51,50]);
            }
            for x in [-1.22, 1.22] {
                for dz in [-2.5, 2.5] {
                    scene.block([x,1.11,dz], [0.15,2.38,0.15], [121,81,55]);
                }
                scene.block([x,1.11,-0.05], [0.15,0.86,5.1], [116,86,57]);
            }
            carriage_roof(scene,3.54,2.7);
            for s in [-1.,1.] {
                scene.block([s*1.22,3.31,0.],[0.159,0.17,5.21],[92,66,46]);
                for end in [-1.,1.] {
                    let x = s*1.23;
                    scene.face(&[[x,2.59,end*2.48],[x,2.78,end*2.48],
                        [x,3.33,end*1.93],[x,3.33,end*1.74]],[139,93,57]);
                }
            }
            scene.cylinder([0.,3.32,0.],0.204,0.16,1,[70,73,64]);
            scene.cylinder([0.,3.22,0.],0.13,0.11,1,[241,201,127]);
            scene.block([0.0,1.11,0.0], [1.55,0.74,0.85], [106,72,48]);
            scene.block([0.0,1.85,0.0], [1.72,0.14,0.96], [135,95,58]);
            scene.block([0.28,1.99,0.0], [0.51,0.24,0.37], [88,101,100]);
        }
        Wagon::Spotlight => {
            scene.cylinder([0.,1.83,0.],0.59,0.14,1,[51,58,57]);
            scene.cylinder([0.,1.96,0.],0.32,0.18,1,trim);
            scene.block([0.,2.71,0.],[1.56,0.14,0.15],trim);
            for s in [-1.,1.] {
                scene.cylinder([s*0.73,2.95,-0.14],0.315,0.18,2,[51,58,57]);
                scene.cylinder([s*0.73,2.95,-0.26],0.217,0.12,2,[73,81,76]);
                for i in -2..=2 {
                    scene.block([s*0.872,1.25,0.2*i as f32],[0.04,0.36,0.08],[43,55,50]);
                }
            }
            for x in [-0.73,0.73] {
                scene.cylinder([x,2.95,0.36],0.41,0.084,2,trim);
            }
            scene.block([0.0,1.11,0.0], [1.74,0.68,1.55], [86,101,93]);
            scene.cylinder([0.0,2.36,0.0], 0.17, 1.24, 1, [114,124,111]);
            for x in [-0.73, 0.73] {
                scene.cylinder([x,2.95,0.16], 0.38, 0.47, 2, [91,103,99]);
                scene.emissive = lamp_on;
                scene.cylinder([x,2.95,0.43], 0.30, 0.10, 2,
                    if lamp_on { [255,227,151] } else { [109,117,105] });
                scene.emissive = false;
            }
        }
    }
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

    fn limb(&mut self, from: Vertex, to: Vertex, base: [f32; 2], tip: [f32; 2], color: Color) {
        let delta: Vertex = std::array::from_fn(|i| to[i] - from[i]);
        let length = delta.iter().map(|value| value * value).sum::<f32>().sqrt();
        let direction = delta.map(|value| value / length);
        let reference = if direction[1].abs() > 0.94 { [0.0,0.0,1.0] } else { [0.0,1.0,0.0] };
        let cross = |a: Vertex,b: Vertex| [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
        let right = cross(direction, reference);
        let scale = right.iter().map(|value| value * value).sum::<f32>().sqrt();
        let right = right.map(|value| value / scale);
        let up = cross(right, direction);
        let local = |center: Vertex, r: [f32; 2], i: usize| {
            let (s,c) = ((i as f32 + 0.5) * std::f32::consts::TAU / 8.0).sin_cos();
            std::array::from_fn(|j| center[j] + right[j]*r[0]*c + up[j]*r[1]*s)
        };
        let world = |p: Vertex| std::array::from_fn(|j|
            self.origin[j] + (0..3).map(|k| self.axes[k][j] * p[k]).sum::<f32>());
        for i in 0..8 {
            let a = local(from,base,i);
            let b = local(from,base,i+1);
            let c = local(to,tip,i+1);
            let d = local(to,tip,i);
            self.scene.face(&[world(a),world(b),world(c),world(d)], color);
            self.scene.face(&[world(from),world(b),world(a)], color);
            self.scene.face(&[world(to),world(d),world(c)], color);
        }
    }

    fn part(&mut self, [x, y, z]: Vertex, [width, height, depth]: Vertex, color: Color) {
        if chamfered_box(self.eye,[x,y,z],[width,height,depth],|points,shade| {
            let mut world = [[0.;3];8];
            for (p,out) in points.iter().zip(&mut world) {
                *out = std::array::from_fn(|i|
                    self.origin[i]+(0..3).map(|j|self.axes[j][i]*p[j]).sum::<f32>());
            }
            self.scene.face(&world[..points.len()],mix(color,if shade<0. {INK} else {WHITE},shade.abs()));
        }) { return; }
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
    let kick = (game.shot_flash / 0.09).clamp(0.0, 1.0).powi(2);
    let origin = |[x, y, z]: Vertex| [x + 0.30, y + z * kick * 0.14, z - kick * 0.11];
    let steel = [39, 51, 59];
    let walnut = [139, 65, 36];
    let casing = [158, 111, 63];
    for (from, to, start, end, color) in [
        ([0.0,-0.27,0.68], [0.0,-0.27,1.40], [0.094,0.094], [0.060,0.060], steel),
        ([0.0,-0.34,0.71], [0.0,-0.34,1.21], [0.075,0.069], [0.064,0.061], [58,72,73]),
        ([0.0,-0.39,0.28], [0.0,-0.32,0.52], [0.17,0.19], [0.12,0.15], walnut),
        ([0.0,-0.36,0.75], [0.0,-0.36,1.08], [0.125,0.115], [0.102,0.092], walnut),
        ([-0.26,-0.62,0.57], [-0.034,-0.42,0.95], [0.18,0.17], [0.090,0.090], [84,92,69]),
        ([0.17,-0.61,0.28], [0.055,-0.40,0.52], [0.15,0.14], [0.10,0.11], [85,90,68]),
    ] {
        model.limb(origin(from), origin(to), start, end, color);
    }
    let mut part = |at, size, color| model.part(origin(at), size, color);
    for z in [0.49,0.69] {
        part([0.,-0.386,z],[0.139,0.154,0.023],[196,142,72]);
    }
    part([0.0,-0.38,0.60], [0.13,0.146,0.29], steel);
    part([0.067,-0.344,0.61], [0.018,0.083,0.21], [111,122,116]);
    part([0.079,-0.319,0.57], [0.018,0.030,0.032], casing);
    part([0.0,-0.385,1.10], [0.135,0.13,0.055], steel);
    part([0.0,-0.222,0.76], [0.083,0.035,0.054], steel);
    for x in [-0.028, 0.028] { part([x,-0.191,0.76], [0.017,0.022,0.029], steel); }
    part([0.0,-0.238,1.34], [0.021,0.045,0.030], [150,132,90]);
    part([0.0,-0.455,0.59], [0.084,0.027,0.22], steel);
    part([0.0,-0.445,0.69], [0.082,0.073,0.022], steel);
    part([0.0,-0.433,0.50], [0.077,0.066,0.025], steel);
    part([-0.015,-0.43,0.96], [0.13,0.081,0.11], [112,95,71]);
    if game.shot_flash > 0.0 {
        part([0.0,-0.30,1.47], [0.14 * kick,0.14 * kick,0.28 * kick], [255,181,70]);
        part([0.0,-0.285,1.54], [0.065 * kick,0.065 * kick,0.23 * kick], WHITE);
    }
}

fn draw_horse(scene: &mut Scene, x: f32, y: f32, z: f32, yaw: f32, stride: f32) {
    let mut model = Model::new(scene, [x,y,z], yaw, 0.0);
    let coat = [151,78,43];
    let mane = [55,38,33];
    for lx in [-0.27_f32, 0.27] {
        for lz in [-0.61_f32, 0.62] {
            let swing = stride * lx.signum() * lz.signum();
            let lift = swing.max(0.0);
            let knee = [lx,0.61+lift*0.5,lz+0.13*lz.signum()+swing*0.5];
            let ankle = [lx,0.14+lift,lz+swing];
            model.limb([lx*0.74,1.34,lz],knee,[0.19,0.23],[0.093,0.10],coat);
            model.limb(knee,ankle,[0.09,0.095],[0.071,0.075],[91,52,36]);
            model.limb(ankle,[lx,lift,lz+swing+0.04],[0.09,0.1],[0.117,0.144],mane);
        }
        model.part([lx*1.49,1.23,-0.21],[0.14,0.36,0.47],[98,52,37]);
        model.part([lx*1.51,1.38,-0.21],[0.15,0.14,0.49],[139,76,44]);
        model.part([lx*1.82,1.32,-0.21],[0.032,0.095,0.072],GOLD);
    }
    model.limb([0.,1.49,-0.84],[0.,0.61,-1.23],[0.14,0.13],[0.071,0.057],mane);
    model.limb([0.,1.68,0.42],[0.,2.28,0.88],[0.09,0.15],[0.064,0.12],mane);
    let mut part = |at, size, color| model.part(at, size, color);
    part([0.,2.19,1.48],[0.082,0.037,0.26],[221,200,158]);
    part([0.0,1.12,-0.56], [0.72,0.46,0.48], coat);
    part([0.0,1.96,1.57], [0.41,0.27,0.25], [109,70,53]);
    part([0.0,1.75,0.58], [0.33,0.48,0.22], mane);

    part([0.0,1.65,-0.09], [0.95,0.11,0.66], [143,56,48]);
    part([0.0,1.75,-0.09], [0.55,0.13,0.56], mane);
    for lx in [-0.15, 0.15] {
        part([lx,2.33,1.01], [0.10,0.30,0.14], coat);
        part([lx.signum()*0.234,2.20,1.37], [0.025,0.06,0.09], mane);
    }
    model.limb([0.0,1.32,-0.95], [0.0,1.35,0.52], [0.34,0.35], [0.40,0.44], coat);
    model.limb([0.0,1.35,0.52], [0.0,1.44,0.96], [0.40,0.44], [0.23,0.32], coat);
    model.limb([0.0,1.50,0.56], [0.0,2.13,1.01], [0.25,0.34], [0.19,0.22], coat);
    model.limb([0.0,2.18,0.93], [0.0,2.08,1.62], [0.23,0.22], [0.18,0.12], coat);
}

#[test]
fn model_geometry_is_finite() {
    let game = Game::with_seed(42);
    let mut scene = Scene::new(&game,1280,720,Vec::new());
    for eye in [[3.,2.,4.],[-5.,6.,-24.],[2.,3.,58.]] {
        scene.eye = eye;
        scene.vertices.clear();
        draw_locomotive(&mut scene,&game);
        for kind in Wagon::ALL {
            for lit in [false,true] {
                draw_wagon(&mut scene,kind,lit,0);
                assert!(!scene.emissive);
            }
        }
        for item in Furniture::ALL { draw_placeable(&mut scene,item); }
        for stride in [-0.26,0.,0.26] { draw_horse(&mut scene,0.,0.,0.,0.,stride); }
        draw_weapon(&mut scene,&game);
        draw_track(&mut scene,0.,0.,0.,true,0.);
        assert!(!scene.vertices.is_empty());
        assert_eq!(scene.vertices.len()%3,0);
        for v in &scene.vertices {
            assert!(v.position.into_iter().chain(v.normal).all(f32::is_finite));
            assert!(v.normal.iter().any(|n| n.abs()>1e-10));
        }
    }
}

pub(crate) fn hud(dc: Handle, width: i32, height: i32, game: &Game, menu: &Ui) {
    let (w,h)=canvas(width,height);
    unsafe {
        SetMapMode(dc,8);
        SetWindowExtEx(dc,w,h,std::ptr::null_mut());
        SetViewportExtEx(dc,width,height,std::ptr::null_mut());
    }
    let profile=if menu.profile==0{"Авто"}else{crate::game::crew::NAMES[menu.profile as usize]};
    if let Some(value)=&menu.direct{
        let guest=menu.page==Page::Title;
        let (x,y)=(w/2-260,h/2-158);
        let (ip,pin)=value.split_once(' ').unwrap_or((value,""));
        let second=value.contains(' ');
        rect(dc,0,0,w,h,[7,14,21]);
        tile(dc,x,y,520,316,16,[19,29,39]);
        label(dc,x+22,y+17,25,GOLD,if guest{"Войти в рейс"}else{"Создать сервер"});
        label(dc,x+383,y+23,15,[150,184,179],"UDP 38572");
        label(dc,x+22,y+63,15,WHITE,if guest{"IPv4 ведущего"}else{"Ваш IPv4 в VPN"});
        label(dc,x+327,y+63,15,WHITE,"Пароль · 6 цифр");
        for (left,width,active,text) in [(22,291,!second,ip),(327,171,second,pin)]{
            tile(dc,x+left,y+87,width,43,9,RAISED);
            if active{rect(dc,x+left+7,y+128,width-14,2,GOLD);}
            let s=if active{format!("{text}_")}else if !guest && text.is_empty(){"Авто".into()}else{text.into()};
            label(dc,x+left+10,y+96,20,WHITE,&s);
        }
        let choice=if guest{format!("F4   Позывной и одежда     ·     {profile}")}else{format!("F1   Мест вместе с ведущим     ·     {} / 4",menu.seats)};
        label(dc,x+22,y+148,18,GOLD,&choice);
        label(dc,x+22,y+185,15,[163,202,192],if guest{"Выбери прежний позывной, чтобы вернуть вещи."}else{"Оставь пароль пустым для автоматического выбора."});
        label(dc,x+22,y+207,15,[163,202,192],"Tab или пробел — к паролю. Только для доверенной сети.");
        label(dc,x+22,y+235,16,[255,146,117],&menu.vpn_error);
        rect(dc,x+22,y+264,476,1,[70,99,94]);
        label(dc,x+22,y+278,16,GOLD,"Enter   подтвердить       Del   очистить       Esc   назад");
        return;
    }
    if menu.village_scene.is_some() {
        rect(dc, 0, 0, w, 45, INK);
        rect(dc, 0, h - 95, w, 95, INK);
        label(dc, 27, h - 83, 27, GOLD, "Северная");
        label(dc, 27, h - 49, 16, WHITE, "Последний сигнал  ·  Enter / Esc — пропустить");
        return;
    }
    if menu.page != Page::Playing {
        ui::draw(dc, w, h, game, menu);
        if menu.page==Page::Title && h>558 {label(dc,25,h-36,14,MUTED,&format!("F7   Поиск в LAN       F4   Позывной и одежда   /   {profile}"));}
        if menu.page==Page::Pause && game.road.net==0 {label(dc,16,h-25,14,GOLD,"В игре   F6  Открыть LAN     F9  Открыть по IP / VPN");}
        return;
    }

    if menu.help{shortcuts(dc,w,h,&menu.settings);return;}
    let cfg=&menu.settings;
    if road_hud(dc,w,h,game,cfg){return;}
    if game.road.net!=0{crew_hud(dc,w,h,game,cfg);}
    if game.road.field.ice>0.{label(dc,w/2-110,h/2+45,22,GOLD,"Тонкий лёд! К берегу!");}
    if !menu.room.is_empty(){
        rect(dc,w/2-178,80,356,28,INK);
        label(dc,w/2-170,85,15,GOLD,&menu.room);
    }
    if let Some(i)=game.yard { yard_panel(dc,w,h,game,i,cfg); return; }
    if let Some(i)=game.door_near(){
        rect(dc,16,218,191,26,INK);
        fit(dc,23,222,178,14,GOLD,&cfg.hint(if game.closed.contains_key(&i) {"F  Открыть дверь"} else {"F  Закрыть дверь"}));
    }
    let dim=MUTED;
    let compact=w<900 || h<580;
    let vitals_width=if compact{178}else{216};
    tile(dc,16,16,vitals_width,if compact{114}else{132},13,INK);
    for (i,(name,v,c)) in [("Здоровье",game.health,[255,125,109]),("Сытость",game.hunger,GOLD),("Вода",game.thirst,[107,200,249])].into_iter().enumerate(){
        let y=27+i as i32*23;
        tile(dc,29,y+5,7,7,4,c);
        label(dc,43,y,13,WHITE,name);
        gauge(dc,111,y+6,vitals_width-138,v/100.,c);
        if !compact{label(dc,196,y,12,dim,&format!("{v:.0}"));}
    }
    rect(dc,30,96,vitals_width-28,1,RULE);
    fit(dc,30,102,vitals_width-24,14,WHITE,&format!("{}  Еда {}     {}  Вода {}",cfg.binding(4),game.food,cfg.binding(5),game.water));
    if !compact{fit(dc,30,123,vitals_width-24,13,dim,&format!("Доски  {}     Металл  {}",game.wood,game.metal));}
    let condition = if game.fuel_leak() && game.engine_fault().is_some() {
        format!("Поезд {:.0}% · Перегрев, течь", game.condition)
    } else if game.fuel_leak() {
        format!("Поезд {:.0}% · Течь", game.condition)
    } else if let Some(fault) = game.engine_fault() {
        format!("Поезд {:.0}% · {fault}", game.condition)
    } else if game.fuel_patch_remaining > 0.0 {
        format!("Заплатка · {:.0} м", game.fuel_patch_remaining.ceil())
    } else if game.cooling_remaining > 0.0 {
        format!("Охлаждение · {:.0} м", game.cooling_remaining.ceil())
    } else if game.reserve_water > 0 {
        format!("Поезд {:.0}%  ·  В цистерне {}", game.condition, game.reserve_water)
    } else { format!("Поезд {:.0}%", game.condition) };
    let dash_x=w-274;
    let dash_y=h-172;
    let region=game.biome(if game.aboard {game.train}else{game.z});
    let climate=if game.storm()>0.{"Буря"}else if region==4 {"Снег"} else if game.rain()>0.1 {"Гроза"} else if game.day_clock<10. || game.day_clock>154. {"Туман"} else {"Ясно"};
    tile(dc,dash_x,dash_y,258,156,15,INK);
    dial(dc,dash_x+56,dash_y+58,game.speed*3.6);
    let dx=dash_x+111;
    fit(dc,dx,dash_y+13,135,21,WHITE,&format!("{:.2} км",game.distance() as f64/1000.));
    fit(dc,dx,dash_y+45,135,15,GOLD,&format!("Топливо  {:.1} л",game.fuel));
    gauge(dc,dx,dash_y+70,129,game.fuel/50.,GOLD);
    rect(dc,dash_x+16,dash_y+101,226,1,RULE);
    fit(dc,dash_x+16,dash_y+108,226,14,if game.engine_fault().is_some() || game.fuel_leak(){[255,133,109]}else{COOL},&condition);
    fit(dc,dash_x+16,dash_y+130,226,13,dim,&format!("Канистры  {}      Вагоны  {}",game.cans,game.wagons.len()));
    if let Some(house)=game.next_house(){
        let y=if compact{138}else{156};
        let d=house.z-game.train;
        tile(dc,16,y,vitals_width,54,10,INK);
        tile(dc,29,y+13,4,28,2,COOL);
        fit(dc,43,y+6,vitals_width-36,15,WHITE,house.kind().label());
        fit(dc,43,y+28,vitals_width-36,13,dim,&format!("{}  /  {:.0} м {}",if house.x>0.{"Справа"}else{"Слева"},d.abs(),if d<0.{"назад"}else{""}));
    }
    let meter_x=w-274;
    tile(dc,meter_x,16,258,59,12,INK);
    let minutes = (360 + (game.day_clock / DAY_LENGTH * 1440.0) as u32) % 1440;
    let phase = if game.is_night() { "Ночь" } else if game.darkness() == 0.0 { "День" }
        else if game.day_clock > 120.0 { "Рассвет" } else { "Сумерки" };
    fit(dc,meter_x+14,23,151,17,WHITE,&format!("{phase} {}  ·  {:02}:{:02}",game.day,minutes/60,minutes%60));
    fit(dc,meter_x+170,26,82,13,GOLD,&format!("Патроны {}",game.ammo));
    label(dc,meter_x+15,49,14,dim,&format!("{}    ·    {climate}",["Пустыня","Лес","Каньон","Болота","Снежные горы"][region]));
    if game.hurt_flash > 0.0 {
        let red = [189,73,55];
        rect(dc, 0, 0, w, 4, red);
        rect(dc, 0, h - 4, w, 4, red);
        rect(dc, 0, 0, 4, h, red);
        rect(dc, w - 4, 0, 4, h, red);
    }

    let storm = game.storm();
    let eta = game.storm_eta();
    let mut next_panel_y = 82;
    if storm > 0.0 || eta < 14.0 {
        rect(dc, meter_x, next_panel_y, 258, 56, INK);
        next_panel_y += 64;
        let x = meter_x + 13;
        if storm > 0.0 {
            label(dc, x, 86, 18, GOLD, "Песчаная буря");
            label(dc, x, 111, 15, WHITE, if game.sheltered() { "Ты в укрытии" } else { "На улице быстрее растёт жажда" });
        } else {
            label(dc, x, 86, 18, GOLD, &format!("Буря через {:.0} с", eta.ceil()));
            label(dc, x, 111, 15, WHITE, "Кабина и дом укроют от ветра");
        }
    }


    if game.aboard && game.road.net!=2{
        let y=if compact{200}else{218};
        tile(dc,16,y,vitals_width,if game.cab{79}else{56},10,INK);
        fit(dc,29,y+8,vitals_width-25,14,COOL,&format!("АКБ  {:.0}%   ·   {}",game.battery,if game.generator{"Зарядка"}else{"Генератор выкл"}));
        fit(dc,29,y+30,vitals_width-25,13,WHITE,&cfg.hint(if game.reverse{"Задний ход   /   V   Реверс"}else if game.lit(){"Свет вкл    /    V   Реверс"}else{"Свет выкл    /    V   Реверс"}));
        if game.cab{fit(dc,29,y+52,vitals_width-25,13,GOLD,&format!("{:.1} бар    ·    {}",game.pressure,if game.throttle>0.{"Тяга"}else if game.throttle<0.{"Торможение"}else{"Свободный ход"}));}
    }
    let hint=cfg.hint(&game.marker());
    if !hint.is_empty(){
        let span=(w-560).clamp(145,380).min(label_width(dc,16,&hint)+38);
        let y=if w<710{91}else{16};
        tile(dc,(w-span)/2,y,span,34,16,INK);
        fit(dc,(w-span)/2+16,y+6,span-29,16,GOLD,&hint);
    }
    if game.blood(){tile(dc,w/2-86,54,172,26,12,INK);centered(dc,w/2,58,14,[255,120,105],"Кровавая луна");}
    if cfg.tips{
    let controls = if game.road.net==2 && game.road.field.driver!=game.road.field.me { [("E","Действие"),("Q","Осмотр"),("I","Рюкзак"),("Esc","Выйти")] }
        else if game.road.field.driving { [("W","Газ"),("S","Назад"),("8","Выйти"),("Tab","Карта")] }
        else if game.aboard { [("W", "Тяга"), ("S", "Тормоз"), ("E", "Выйти"), ("T", "Радио")] }
        else if game.mounted.is_some() { [("WASD", "Верхом"), ("E", "Спешиться"), ("ЛКМ", "Огонь"), ("Esc", "Меню")] }
        else { [("WASD", "Ходьба"), ("Пробел", "Прыжок"), ("E", "Действие"), ("ЛКМ", "Огонь")] };
    let mapped=controls.map(|(key,text)|(cfg.key_text(key),text));
    let controls=mapped.each_ref().map(|(key,text)|(key.as_str(),*text));
    let mut control_x=26;
    let dock=if game.road.net!=0{h-48}else{h-53};
    let width=(dash_x-26).min(controls.iter().chain([("F1","Клавиши")].iter()).map(|(k,a)|label_width(dc,13,k)+label_width(dc,13,a)+37).sum::<i32>()+9);
    tile(dc,16,dock,width,38,10,INK);
    for (key,action) in controls.into_iter().chain([("F1","Клавиши")]){
        let kw=label_width(dc,13,key)+16;
        let cw=kw+label_width(dc,13,action)+21;
        if control_x+cw>width+24{break;}
        tile(dc,control_x,dock+7,kw,24,6,RAISED);
        label(dc,control_x+8,dock+10,13,GOLD,key);
        label(dc,control_x+kw+6,dock+10,13,WHITE,action);
        control_x+=cw;
    }
    }

    if w >= 570 && game.radio_time > 0.0 {
        let lines=wrap(dc,14,228,&game.radio);
        let height=36+18*lines.len() as i32;
        tile(dc,meter_x,next_panel_y,258,height,11,INK);
        for i in 0..5{
            let bar=[5,10,15,8,4][i];
            tile(dc,meter_x+14+i as i32*4,next_panel_y+16-bar/2,2,bar,1,COOL);
        }
        label(dc,meter_x+42,next_panel_y+7,13,COOL,&cfg.hint("РАДИО    /    T"));
        for (i,line) in lines.iter().enumerate(){label(dc,meter_x+14,next_panel_y+28+i as i32*18,14,WHITE,line);}
        next_panel_y+=height+8;
    }
    if w>=570 && game.aboard && let Some(d)=game.village_distance(){
        rect(dc,meter_x,next_panel_y,258,58,INK);
        label(dc,meter_x+13,next_panel_y+6,16,GOLD,&format!("Северная · {d:.0} м"));
        label(dc,meter_x+13,next_panel_y+30,14,WHITE,"Автоматическая остановка");
    } else if w >= 570 && game.aboard && let Some((fork, distance)) = game.approach() {
        rect(dc, meter_x, next_panel_y, 258, 83, INK);
        label(dc, meter_x + 13, next_panel_y + 6, 16, GOLD, &format!("Развилка через {:.0} м", distance));
        let chosen = game.chosen_route(fork);
        let options: &[(Route, &str)] = &[(Route::Water, "A  Вода · быстрый путь"), (Route::Depot, "D  Склад · медленная ветка")];
        for (row, &(route, text)) in options.iter().enumerate() {
            fit(dc,meter_x+13,next_panel_y+29+row as i32*23,232,15,if chosen==route{GOLD}else{WHITE},&cfg.hint(text));
        }
    }



    let action_hint = match game.action() {
        Some(Action::VoiceRecording) => "E — прослушать диктофон",
        Some(Action::Drive) => "E — к управлению поездом",
        Some(Action::Craft) => "E — открыть чертежи верстака",
        Some(Action::PlaceFurniture(_)) => "E — обставить вагон",
        Some(Action::FindFurniture(_, _)) => "E — забрать мебель",
        Some(Action::WagonService(Wagon::Power)) => "E — переключить генератор",
        Some(Action::WagonService(Wagon::Greenhouse)) => "E — посеять за 1 воду / проверить рост / собрать",
        Some(Action::WagonService(Wagon::Water)) => "E — наполнить флягу из цистерны",
        Some(Action::WagonService(Wagon::Workshop)) => "E — отремонтировать поезд за 2 металлолома",
        Some(Action::WagonService(Wagon::Spotlight)) if game.spotlight_on => "E — выключить прожектор",
        Some(Action::WagonService(Wagon::Spotlight)) => "E — включить прожектор",
        Some(Action::WagonService(Wagon::Cargo)) => "E — открыть склад",
        Some(Action::WagonService(Wagon::Flatbed | Wagon::Shelter)) => "",
        Some(Action::Generator(_)) => "E — запустить генератор за канистру или 27 л",
        Some(Action::StationCache(_)) => "E — забрать припасы со склада",
        Some(Action::Loot(site)) if site.kind() == SiteKind::WaterTower => "E — наполнить фляги",
        Some(Action::Loot(_)) => "E — обыскать ящик с припасами",
        Some(Action::Salvage(_)) => "Удерживай E, чтобы разобрать обломки вагона",
        Some(Action::ClearTunnel(_)) => "Удерживай E, чтобы расчистить рельсы",
        Some(Action::FillAtLake) => "E — наполнить фляги у озера",
        Some(Action::CoolEngine) if game.water > 0 => "E — охладить локомотив за 1 флягу",
        Some(Action::CoolEngine) => "Для охлаждения нужна фляга воды",
        Some(Action::PatchFuelLine) => "E — временно устранить течь",
        Some(Action::Trade) if game.metal >= PUMP_PRICE => "E — обменять 3 металлолома на топливо",
        Some(Action::Trade) => "Топливный автомат  ·  Нужно 3 металлолома",
        Some(Action::Mount(_)) => "E — сесть на лошадь",
        Some(Action::Dismount) => "E — спешиться",
        None if !game.aboard && game.near_ladder() && !game.wagons.is_empty() && game.y<DECK-0.1 =>
            "Поднимись по боковым ступеням между кабиной и вагоном",
        None if !game.aboard && game.near_ladder() => "Войди через заднюю дверь кабины",
        None if !game.aboard && game.mounted.is_none() && game.near_train() && game.y < DECK =>
            "Ступени в кабину находятся позади локомотива",
        None if game.aboard && game.tunnel_stop_distance().is_some_and(|distance| distance < 0.05) =>
            "Завал впереди · E — выйти из поезда",
        None if game.aboard && game.tunnel_warning_interval().is_some() =>
            "Слышен гул впереди · S — притормозить",
        None if game.aboard && game.tunnel_near(game.train, 0.0).is_some() =>
            "Тоннель с погасшими огнями",
        None if game.aboard && Lake::near(game.origin(), game.train, 24.0).is_some() =>
            "Озеро слева · E — выйти и набрать воды",
        None if game.aboard && game.fuel <= 0.0 => "Бак пуст.  E — выйти и искать топливо",
        None if game.aboard && game.is_night() && game.speed < 1.0 && !game.zombies.is_empty() =>
            "Ночью стоящий поезд уязвим  ·  W — тронуться",
        None => "",
    };
    if game.furniture_edit.is_some() {
        rect(dc, 16, h - 128, (w - 32).max(1), 81, INK);
        label(dc, 28, h - 120, 16, GOLD, "Наведи прицел на пол");
        label(dc, 28, h - 98, 16, WHITE, &cfg.hint("ЛКМ / E — поставить  ·  R — повернуть  ·  Esc — отменить"));
        if game.notice_time > 0.0 { label(dc, 28, h - 76, 16, WHITE, &game.notice); }
        rect(dc, w / 2 - 4, h / 2, 9, 1, GOLD);
        rect(dc, w / 2, h / 2 - 4, 1, 9, GOLD);
        return;
    }
    if game.school_caption>0. {
        subtitle(dc,w,h,"КОЛЯ",crate::story::KOLYA);
        return;
    }
    if menu.recording_time>0.{
        subtitle(dc,w,h,"СЕВЕРНАЯ    /    ЗАПИСЬ ЛИДЫ",crate::story::recording_line(menu.recording_time));
        return;
    }
    if game.notice_time>0. && crate::story::CLUES.iter().any(|c|c.2==game.notice){
        subtitle(dc,w,h,if game.notice==crate::story::BOARD{"СЕВЕРНАЯ    /    НА ДОСКЕ"}else{"КОЛЯ    /    СЕВЕРНАЯ"},&game.notice);
        return;
    }
    let hint = if game.signal_stage == 2 && game.signal_village().is_some_and(|(_, z)| {
        (if game.aboard { game.train } else { game.z } - z).abs() < 45.0
    }) && game.action().is_none() { "Северная · Найди диктофон на площади   ·   Q  Осмотр" }
        else if game.resting { "Отдых до рассвета  ·  X — встать" }
        else if game.notice_time > 0.0 { game.notice.as_str() }
        else if game.can_bunk() && game.is_night() { "X — отдохнуть до рассвета" }
        else { action_hint };
    if !game.aboard && cfg.aim {
        let aim = if game.hit_flash > 0.0 { GOLD } else { WHITE };
        rect(dc, w / 2 - 3, h / 2, 7, 1, aim);
        rect(dc, w / 2, h / 2 - 3, 1, 7, aim);
    }
    let formatted=cfg.hint(hint);
    let hint=formatted.as_str();
    if !hint.is_empty() {
        let size = if w >= 720 { 17 } else { 14 };
        let width = (24 + label_width(dc, size, hint)).min(w - 32).max(1);
        let beside_dash = (dash_x - width - 10) >= 16;
        let x = if beside_dash { ((w - width) / 2).min(dash_x - width - 10) } else { (w - width) / 2 };
        let y = if beside_dash && game.road.net==0 { h - 105 } else { dash_y - 42 };
        rect(dc, x, y, width, 34, INK);
        fit(dc,x+12,y+5,width-24,size,GOLD,hint);
        if game.salvage_progress > 0.0 {
            rect(dc, x, y + 31, (width as f32 * game.salvage_progress) as i32, 3, GOLD);
        }
    }
}



