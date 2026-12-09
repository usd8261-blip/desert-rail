pub const RECORDING_SEGMENT: f32 = 7.0;
pub const RECORDING_DURATION: f32 = RECORDING_SEGMENT * RECORDING.len() as f32;

pub const ARRIVAL_LENGTH: f32 = 7.0;
pub const BUILDINGS: [(f32, f32); 5] = [(-10.0, -15.0), (1.0, -12.0), (12.0, -9.0), (-11.0, 10.0), (9.0, 14.0)];
pub const RECORDING: [&str; 3] = [
    "Диспетчерская Северной. Если слышишь эту запись, мы уже ушли.",
    "Они пришли ночью. Выжившие ушли на север вдоль рельсов.",
    "Ищи следующий ретранслятор. Мы оставим его включённым.",
];
