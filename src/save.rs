use std::{
    fs::{self, File},
    hash::Hash,
    io::{self, Read, Write},
    path::PathBuf,
};

use super::{DAY_LENGTH, Game, HashMap, HashSet, Route, Wagon, Zombie};

const HEADER: &[u8] = b"DESERT-RAIL\x01";
const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Summary {
    pub day: u32,
    pub distance: u64,
    pub wagons: usize,
}

impl From<&Game> for Summary {
    fn from(game: &Game) -> Self {
        Self { day: game.day, distance: game.distance(), wagons: game.wagons.len() }
    }
}

pub struct Slot {
    file: Option<PathBuf>,
}

impl Slot {
    pub fn user() -> Self {
        Self {
            file: std::env::var_os("LOCALAPPDATA")
                .map(|dir| PathBuf::from(dir).join("DesertRail").join("journey.sav")),
        }
    }

    #[cfg(test)]
    pub(crate) fn isolated() -> Self {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let file = std::env::temp_dir().join(format!("desert-rail-{}-{nonce}.sav", std::process::id()));
        Self { file: Some(file) }
    }

    fn path(&self) -> io::Result<&std::path::Path> {
        self.file.as_deref().ok_or_else(|| io::Error::other("LOCALAPPDATA is unavailable"))
    }

    pub fn read(&self) -> io::Result<Option<Game>> {
        let file = match File::open(self.path()?) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
        Game::decode(&bytes).map(Some)
    }

    pub fn write(&self, game: &Game) -> io::Result<()> {
        let target = self.path()?;
        let bytes = game.encode();
        if bytes.len() > MAX_BYTES { return Err(io::Error::other("Save is too large")); }
        if let Some(dir) = target.parent() { fs::create_dir_all(dir)?; }
        let temporary = target.with_extension(format!("{}.tmp", std::process::id()));
        let written = (|| {
            let mut file = File::create(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, target)
        })();
        if written.is_err() { let _ = fs::remove_file(temporary); }
        written
    }

    pub fn delete(&self) -> io::Result<()> {
        match fs::remove_file(self.path()?) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

fn invalid() -> io::Error { io::Error::new(io::ErrorKind::InvalidData, "Invalid Desert Rail save") }

fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c9dc5, |hash, &byte| (hash ^ u32::from(byte)).wrapping_mul(0x01000193))
}

fn take<'a>(input: &mut &'a [u8], count: usize) -> io::Result<&'a [u8]> {
    let (field, rest) = input.split_at_checked(count).ok_or_else(invalid)?;
    *input = rest;
    Ok(field)
}

trait Wire: Sized {
    fn write(&self, bytes: &mut Vec<u8>);
    fn read(bytes: &mut &[u8]) -> io::Result<Self>;
}

macro_rules! numbers {
    ($($kind:ty),+) => {$(
        impl Wire for $kind {
            fn write(&self, bytes: &mut Vec<u8>) { bytes.extend(self.to_le_bytes()); }
            fn read(bytes: &mut &[u8]) -> io::Result<Self> {
                let field = take(bytes, std::mem::size_of::<Self>())?;
                Ok(Self::from_le_bytes(field.try_into().map_err(|_| invalid())?))
            }
        }
    )+};
}

numbers!(u8, u32, u64, i64);

macro_rules! finite_floats {
    ($(($kind:ty, $bits:ty)),+) => {$(
        impl Wire for $kind {
            fn write(&self, bytes: &mut Vec<u8>) { self.to_bits().write(bytes); }
            fn read(bytes: &mut &[u8]) -> io::Result<Self> {
                let value = Self::from_bits(<$bits>::read(bytes)?);
                if value.is_finite() { Ok(value) } else { Err(invalid()) }
            }
        }
    )+};
}

finite_floats!((f32, u32), (f64, u64));

impl Wire for bool {
    fn write(&self, bytes: &mut Vec<u8>) { u8::from(*self).write(bytes); }
    fn read(bytes: &mut &[u8]) -> io::Result<Self> {
        match u8::read(bytes)? { 0 => Ok(false), 1 => Ok(true), _ => Err(invalid()) }
    }
}

impl<T: Wire> Wire for Option<T> {
    fn write(&self, bytes: &mut Vec<u8>) {
        self.is_some().write(bytes);
        if let Some(value) = self { value.write(bytes); }
    }
    fn read(bytes: &mut &[u8]) -> io::Result<Self> {
        if bool::read(bytes)? { T::read(bytes).map(Some) } else { Ok(None) }
    }
}

impl<A: Wire, B: Wire> Wire for (A, B) {
    fn write(&self, bytes: &mut Vec<u8>) { self.0.write(bytes); self.1.write(bytes); }
    fn read(bytes: &mut &[u8]) -> io::Result<Self> { Ok((A::read(bytes)?, B::read(bytes)?)) }
}

fn read_count(bytes: &mut &[u8]) -> io::Result<usize> {
    let count = u32::read(bytes)? as usize;
    if count > bytes.len() { return Err(invalid()); }
    Ok(count)
}

impl<T: Wire> Wire for Vec<T> {
    fn write(&self, bytes: &mut Vec<u8>) {
        (self.len() as u32).write(bytes);
        for value in self { value.write(bytes); }
    }
    fn read(bytes: &mut &[u8]) -> io::Result<Self> {
        (0..read_count(bytes)?).map(|_| T::read(bytes)).collect()
    }
}

impl Wire for HashSet<i64> {
    fn write(&self, bytes: &mut Vec<u8>) {
        (self.len() as u32).write(bytes);
        for value in self { value.write(bytes); }
    }
    fn read(bytes: &mut &[u8]) -> io::Result<Self> {
        let count = read_count(bytes)?;
        if count > bytes.len() / 8 { return Err(invalid()); }
        (0..count).map(|_| i64::read(bytes)).collect()
    }
}

impl<K: Wire + Eq + Hash, V: Wire> Wire for HashMap<K, V> {
    fn write(&self, bytes: &mut Vec<u8>) {
        (self.len() as u32).write(bytes);
        for (key, value) in self { key.write(bytes); value.write(bytes); }
    }
    fn read(bytes: &mut &[u8]) -> io::Result<Self> {
        let count = read_count(bytes)?;
        (0..count).map(|_| Ok((K::read(bytes)?, V::read(bytes)?))).collect()
    }
}

impl Wire for Wagon {
    fn write(&self, bytes: &mut Vec<u8>) { self.code().write(bytes); }
    fn read(bytes: &mut &[u8]) -> io::Result<Self> {
        Self::ALL.get(u8::read(bytes)? as usize).copied().ok_or_else(invalid)
    }
}

impl Wire for Route {
    fn write(&self, bytes: &mut Vec<u8>) { (*self == Self::Depot).write(bytes); }
    fn read(bytes: &mut &[u8]) -> io::Result<Self> {
        Ok(if bool::read(bytes)? { Self::Depot } else { Self::Water })
    }
}

impl Wire for Zombie {
    fn write(&self, bytes: &mut Vec<u8>) {
        for value in [self.x, self.z, self.y, self.yaw, self.stride, self.attack] { value.write(bytes); }
    }
    fn read(bytes: &mut &[u8]) -> io::Result<Self> {
        let x = f32::read(bytes)?;
        let z = f32::read(bytes)?;
        Ok(Self {
            x, z, y: f32::read(bytes)?, appearance: Self::appearance_at(x, z),
            yaw: f32::read(bytes)?, stride: f32::read(bytes)?, attack: f32::read(bytes)?,
        })
    }
}

// Order is the save format for this version. Reset only transient UI and input effects.
macro_rules! save_fields {
    ($action:ident, $($context:expr),+) => {
        $action!($($context),+;
            loot_seed, origin, train, speed, fuel, aboard, x, y, z, yaw, pitch, vertical_speed, grounded,
            day, day_clock, storm_clock, health, hunger, thirst, cans, wood, metal, food, water, ammo,
            wagons, recipe, condition, reserve_water, cargo_wood, cargo_metal, spotlight_on,
            furniture_stock, furniture_on_wagons, furniture_taken, route_choices, open_stations, looted_stations,
            mounted, horse_stride, hoof_phase, parked_horses, looted, zombies, zombie_serial, spawn_timer, shot_cooldown
        );
    };
}

macro_rules! encode { ($game:expr, $bytes:expr; $($field:ident),+) => { $($game.$field.write($bytes);)+ }; }
macro_rules! decode { ($game:expr, $bytes:expr; $($field:ident),+) => { $($game.$field = Wire::read($bytes)?;)+ }; }

impl Game {
    fn encode(&self) -> Vec<u8> {
        let mut bytes = HEADER.to_vec();
        save_fields!(encode, self, &mut bytes);
        checksum(&bytes).write(&mut bytes);
        bytes
    }

    fn decode(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() > MAX_BYTES { return Err(invalid()); }
        let (body, mut footer) = bytes.split_at_checked(bytes.len().saturating_sub(4)).ok_or_else(invalid)?;
        let mut payload = body.strip_prefix(HEADER).ok_or_else(invalid)?;
        if u32::read(&mut footer)? != checksum(body) { return Err(invalid()); }
        let mut game = Self::with_seed(0);
        save_fields!(decode, game, &mut payload);
        if !payload.is_empty() || game.dead() || game.aboard && game.mounted.is_some()
            || !(0.0..DAY_LENGTH).contains(&game.day_clock) || !(0.0..112.0).contains(&game.storm_clock)
        {
            return Err(invalid());
        }
        Ok(game)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::{Fork, Furniture};

    #[test]
    fn restores_run_state_and_rejects_damaged_data() {
        let mut game = Game::with_seed(23);
        game.origin = 3040;
        game.train = 140.0;
        game.wagons = vec![Wagon::Cargo, Wagon::Shelter];
        game.wood = 17;
        game.cargo_metal = 22;
        game.open_stations.insert(3);
        game.looted.insert(17);
        game.route_choices.insert(4, Route::Depot);
        game.furniture_stock = (2, 1);
        game.furniture_on_wagons.insert(1, 1 << Furniture::Cupboard.code());
        game.parked_horses.insert(3, (20.0, 675.0));
        let encoded = game.encode();
        let recovered = Game::decode(&encoded).unwrap();
        assert_eq!((recovered.loot_seed, recovered.distance(), recovered.wood), (23, 3180, 17));
        assert_eq!(recovered.wagons, game.wagons);
        assert!(recovered.has_wagon_furniture(1, Furniture::Cupboard));
        assert_eq!(recovered.furniture_stock, (2, 1));
        assert!(recovered.station_open(Fork::new(0, 3).station()));
        assert!(!recovered.has_loot(recovered.house(17)));
        assert_eq!(recovered.chosen_route(Fork::new(0, 4)), Route::Depot);
        assert_eq!((recovered.cargo_metal, recovered.parked_horses), (22, game.parked_horses));
        assert!(Game::decode(&encoded[..encoded.len() - 3]).is_err());
        let mut damaged = encoded;
        damaged[20] ^= 0x20;
        assert!(Game::decode(&damaged).is_err());
    }

    #[test]
    fn slot_can_be_replaced_and_deleted() {
        let mut game = Game::new();
        let file = std::env::temp_dir().join(format!("desert-rail-{}-{}.sav", std::process::id(), game.loot_seed));
        let slot = Slot { file: Some(file) };
        assert!(slot.read().unwrap().is_none());
        slot.write(&game).unwrap();
        game.day = 3;
        slot.write(&game).unwrap();
        assert_eq!(slot.read().unwrap().unwrap().day, 3);
        slot.delete().unwrap();
        assert!(slot.read().unwrap().is_none());
    }
}
