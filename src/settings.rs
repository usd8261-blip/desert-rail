use crate::game::save::Slot;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    pub distance: u8,
    pub effects: bool,
    pub shadows: bool,
    pub music: u8,
    pub sound: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self { distance: 2, effects: true, shadows: true, music: 2, sound: 4 }
    }
}

impl Settings {
    pub fn load(slot: &Slot) -> Self {
        slot.settings_path().and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| match bytes.as_slice() {
                [1, distance @ 0..=2, effects @ 0..=1, shadows @ 0..=1, music @ 0..=5, sound @ 0..=5] =>
                    Some(Self { distance: *distance, effects: *effects != 0, shadows: *shadows != 0,
                        music: *music, sound: *sound }),
                _ => None,
            }).unwrap_or_default()
    }

    pub fn store(self, slot: &Slot) -> std::io::Result<()> {
        let path = slot.settings_path().ok_or_else(|| std::io::Error::other("Settings directory unavailable"))?;
        if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
        std::fs::write(path, [1, self.distance, u8::from(self.effects), u8::from(self.shadows), self.music, self.sound])
    }

    pub fn draw_distance(self) -> f32 { [100.0, 175.0, 270.0][self.distance as usize] }
}
