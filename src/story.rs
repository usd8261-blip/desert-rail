pub const SIGNAL: &str = "Коль, у Северной тормозни. Я тебе на площади оставила…";
pub const RECORDING_DURATION: f32 = crate::audio::RECORDING_SECONDS;
const CUES: [f32; RECORDING.len()-1] = [5.95, 11.13];
const _: () = assert!(CUES[0] < CUES[1] && CUES[1] < RECORDING_DURATION);

pub fn recording_line(remaining: f32) -> &'static str {
    let elapsed = RECORDING_DURATION - remaining;
    RECORDING[CUES.partition_point(|&start| start <= elapsed)]
}

pub const ARRIVAL_LENGTH: f32 = 7.0;
pub const BUILDINGS: [(f32, f32); 5] = [(-10.0, -15.0), (1.0, -12.0), (12.0, -9.0), (-11.0, 10.0), (9.0, 14.0)];
pub const RECORDING: [&str; 3] = [
    "Коля, Мишка со мной. Коленки ободрал, а так целый.",
    "Они ночью в школу влезли. Мы через кухню, в окно.",
    "Идём по шпалам на север. У ретранслятора я тебя вызову.",
];

pub const KOLYA: &str = "Чья это кровь?.. Мишка, только бы не твоя.";
// School coordinates relative to the recorder square. The kitchen faces west.
pub fn inside_school(x:f32,z:f32)->bool {
    (6.0..16.0).contains(&x) && (-4.0..8.0).contains(&z)
}

pub fn school_wall(x:f32,z:f32)->bool {
    if !(5.78..16.22).contains(&x) || !(-4.22..8.22).contains(&z) {return false;}
    x>15.78 || z< -3.78 || z>7.78
        || (x<6.22 && (z-4.).abs()>0.93)
        || ((z-2.).abs()<0.17 && (x-8.).abs()>0.92)
        || (x>14.68 && z<1.6)
        || ((x-11.6).abs()<0.72 && (z+1.4).abs()<1.62)
        || [10.5,13.2].iter().any(|a| (x-a).abs()<0.68 && ((z-3.7).abs()<0.88 || (z-6.3).abs()<0.88))
}
