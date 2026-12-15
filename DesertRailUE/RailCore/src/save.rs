use std::{
    fs::{self, File},
    hash::Hash,
    io::{self, Read, Write},
    path::PathBuf,
};

use super::{DAY_LENGTH, Game, HashMap, HashSet, Route, Wagon, Zombie};

const HEADER: &[u8] = b"DESERT-RAIL\x08";
const PATCH_HEADER: &[u8] = b"DESERT-RAIL\x07";
const FURNITURE_HEADER: &[u8] = b"DESERT-RAIL\x06";
const COOLING_HEADER: &[u8] = b"DESERT-RAIL\x05";
const TUNNEL_HEADER: &[u8] = b"DESERT-RAIL\x04";
const SPARSE_HEADER: &[u8] = b"DESERT-RAIL\x03";
const DENSE_HEADER: &[u8] = b"DESERT-RAIL\x02";
const LEGACY_HEADER: &[u8] = b"DESERT-RAIL\x01";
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
    pub const COUNT:usize=5;

    // Keep the original file for slot 1 and a distinct temporary path per slot.
    pub fn numbered(&self,index:usize)->Self{
        assert!(index<Self::COUNT);
        let mut file=self.file.clone();
        if index>0 && let Some(path)=file.as_mut(){
            path.set_extension(format!("{}.sav",index+1));
        }
        Self{file}
    }

    pub fn modified(&self)->Option<std::time::SystemTime>{
        self.file.as_ref()?.metadata().ok()?.modified().ok()
    }

    pub(crate) fn settings_path(&self) -> Option<PathBuf> {
        self.file.as_ref().map(|file| file.with_extension("settings"))
    }
    pub(crate) fn at(dir:&std::path::Path) -> Self {
        Self{file:Some(dir.join("journey.sav"))}
    }

    pub(crate) fn user() -> io::Result<Self> {
        let local=std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            .ok_or_else(||io::Error::other("LOCALAPPDATA missing"))?;
        Self::import_once(&local)
    }

    // One-time copy. Original slots and their timestamps stay intact.
    fn import_once(local:&std::path::Path) -> io::Result<Self> {
        let dir=local.join("DesertRailUE");
        let done=dir.join("imported-1.5");
        let slot=Self::at(&dir);
        if done.is_file(){return Ok(slot);}
        fs::create_dir_all(&dir)?;
        let old=Self::at(&local.join("DesertRail"));
        let mut files=vec![old.settings_path().unwrap()];
        for i in 0..Self::COUNT {
            let item=old.numbered(i);
            if let Ok(Some(_))=item.read(){files.push(item.path()?.to_owned());}
        }
        for source in files {
            if !source.is_file(){continue;}
            let target=dir.join(source.file_name().unwrap());
            if target.exists(){continue;}
            let mut reader=File::open(&source)?;
            let info=reader.metadata()?;
            if info.len()>MAX_BYTES as u64 { continue; }
            let tmp=target.with_extension(format!("import.{}",std::process::id()));
            let mut writer=File::create(&tmp)?;
            io::copy(&mut reader,&mut writer)?;
            writer.set_modified(info.modified()?)?;
            writer.sync_all()?;
            drop(writer);
            if !target.exists(){fs::rename(tmp,target)?;}
            else{fs::remove_file(tmp)?;}
        }
        fs::write(done,b"1")?;
        Ok(slot)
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

impl Wire for super::FurniturePose {
    fn write(&self, bytes: &mut Vec<u8>) {
        for value in self.center.into_iter().chain(self.rotation) { value.write(bytes); }
    }

    fn read(bytes: &mut &[u8]) -> io::Result<Self> {
        let center = [f32::read(bytes)?, f32::read(bytes)?, f32::read(bytes)?];
        let rotation = [f32::read(bytes)?, f32::read(bytes)?, f32::read(bytes)?];
        if center.iter().any(|value| value.abs() > 5.0)
            || rotation.iter().any(|value| !(0.0..=std::f32::consts::TAU).contains(value)) {
            return Err(invalid());
        }
        Ok(Self { center, rotation })
    }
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
    fn write(&self, bytes: &mut Vec<u8>) {
        let value: u8 = match self { Self::Water => 0, Self::Depot => 1, Self::Straight => 2, Self::Story => 3 };
        value.write(bytes);
    }
    fn read(bytes: &mut &[u8]) -> io::Result<Self> {
        match u8::read(bytes)? {
            0 => Ok(Self::Water), 1 => Ok(Self::Depot), 2 => Ok(Self::Straight), 3 => Ok(Self::Story),
            _ => Err(invalid()),
        }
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
            x, z, y: f32::read(bytes)?,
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
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut bytes = HEADER.to_vec();
        save_fields!(encode, self, &mut bytes);
        self.dense_forks_through.write(&mut bytes);
        self.cleared_tunnels.write(&mut bytes);
        self.cooling_remaining.write(&mut bytes);
        self.extra_furniture.write(&mut bytes);
        self.furniture_poses.write(&mut bytes);
        self.fuel_patch_remaining.write(&mut bytes);
        self.signal_site.write(&mut bytes);
        self.signal_stage.write(&mut bytes);
        encode!(self, &mut bytes; battery, lights, generator, paint, trim, channel, crops, pressure, school_seen, parked, closed, grit, sidings, reverse, powered, searched, radio_roll, secret_wait);
        encode!(self.road,&mut bytes; charge,cells,reserve,order,quest,broken,shut,opened,cracked);
        encode!(self.road.field,&mut bytes; boards,mods,motor,fire,burn,cook,hole,car,wildfire,grove,mud,snow,packs,loose);
        checksum(&bytes).write(&mut bytes);
        bytes
    }

    fn realign_legacy_position(&mut self) {
        use crate::route::Fork;
        let old_track = |z: f32, route: Route| {
            let from_start = z - Fork::from_position(self.origin, z).start;
            let t = (from_start.min(252.0 - from_start) / 51.0).clamp(0.0, 1.0);
            let bias = if route == Route::Water { -8.0 } else { 12.0 };
            bias * t * t * (3.0 - 2.0 * t)
        };
        let route = self.chosen_route(Fork::from_position(self.origin, self.z));
        let old_rail = old_track(self.z, route);
        let station_shift = self.stations_near(self.z, 7.0)
            .find(|_| (self.x - 23.5).abs() <= 7.6).map(|station| station.x - 23.5);
        let house_shift = self.houses_near(self.z, 6.0).find_map(|house| {
            let old_x = if house.id % 2 == 0 { 14.0 + old_track(house.z, Route::Depot) }
                else { -14.0 + old_track(house.z, Route::Water) };
            ((self.x - old_x).abs() <= 6.5).then_some(house.x - old_x)
        });
        // Preserve the player's offset beside a relocated landmark or train.
        let train_shift = ((self.x - old_rail).abs() <= 6.5
            && self.z >= self.train - 8.15 * self.wagons.len() as f32 - 17.0
            && self.z <= self.train + 10.0).then(|| self.track_x(self.z) - old_rail);
        self.x += station_shift.or(house_shift).or(train_shift).unwrap_or(0.0);
    }

    pub(super) fn decode(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() > MAX_BYTES { return Err(invalid()); }
        let (body, mut footer) = bytes.split_at_checked(bytes.len().saturating_sub(4)).ok_or_else(invalid)?;
        let legacy = body.starts_with(LEGACY_HEADER);
        let dense = body.starts_with(DENSE_HEADER);
        let sparse = body.starts_with(SPARSE_HEADER);
        let header = if legacy { LEGACY_HEADER } else if dense { DENSE_HEADER } else if sparse { SPARSE_HEADER }
            else if body.starts_with(TUNNEL_HEADER) { TUNNEL_HEADER }
            else if body.starts_with(COOLING_HEADER) { COOLING_HEADER }
            else if body.starts_with(FURNITURE_HEADER) { FURNITURE_HEADER }
            else if body.starts_with(PATCH_HEADER) { PATCH_HEADER } else { HEADER };
        let mut payload = body.strip_prefix(header).ok_or_else(invalid)?;
        if u32::read(&mut footer)? != checksum(body) { return Err(invalid()); }
        let mut game = Self::with_seed(0);
        game.signal_site=0;
        save_fields!(decode, game, &mut payload);
        game.dense_forks_through = if dense || legacy {
            // Keep the part of the old route the run has already reached or selected.
            let visited = if game.aboard { game.train } else { game.train.max(game.z) };
            let current = crate::route::Fork::from_position(game.origin, visited).id;
            game.route_choices.keys().copied().max().map_or(current, |choice| choice.max(current))
        } else {
            i64::read(&mut payload)?
        };
        if [HEADER, PATCH_HEADER, FURNITURE_HEADER, COOLING_HEADER, TUNNEL_HEADER].contains(&header) {
            game.cleared_tunnels = HashSet::read(&mut payload)?;
        }
        if [HEADER, PATCH_HEADER, FURNITURE_HEADER, COOLING_HEADER].contains(&header) {
            game.cooling_remaining = f32::read(&mut payload)?;
            if !(0.0..=super::COOLING_RANGE).contains(&game.cooling_remaining) { return Err(invalid()); }
        }
        if [HEADER, PATCH_HEADER, FURNITURE_HEADER].contains(&header) {
            game.extra_furniture = HashMap::read(&mut payload)?;
            game.furniture_poses = HashMap::read(&mut payload)?;
        }
        if header == HEADER || header == PATCH_HEADER {
            game.fuel_patch_remaining = f32::read(&mut payload)?;
            if !(0.0..=super::FUEL_PATCH_RANGE).contains(&game.fuel_patch_remaining) { return Err(invalid()); }
        }
        if header == HEADER {
            game.signal_site = i64::read(&mut payload)?;
            game.signal_stage = u8::read(&mut payload)?;
            if !payload.is_empty() {
                decode!(game, &mut payload; battery, lights, generator, paint, trim, channel, crops, pressure);
                if !payload.is_empty() {game.school_seen=bool::read(&mut payload)?;}
                if !payload.is_empty() {
                    decode!(game,&mut payload; parked, closed, grit);
                    if !payload.is_empty(){decode!(game,&mut payload; sidings,reverse,powered,searched);
                        if !payload.is_empty(){decode!(game,&mut payload; radio_roll,secret_wait);
                            if !payload.is_empty(){decode!(game.road,&mut payload;charge,cells,reserve,order,quest,broken,shut,opened,cracked);
                                let mut sorted=game.road.order.clone(); sorted.sort_unstable();
                                if sorted!=[0,1,2,3,4,5,6] || !(0.0..=100.0).contains(&game.road.charge) || !(0.0..=100.0).contains(&game.road.reserve){return Err(invalid());}
                                if !payload.is_empty(){
                                    decode!(game.road.field,&mut payload;boards,mods,motor,fire,burn,cook,hole,car,wildfire,grove,mud,snow,packs,loose);
                                    if game.road.field.loose.values().any(|items|items.len()>8 || items.iter().any(|(id,_)|*id>6)){return Err(invalid());}
                                    if game.road.field.packs.iter().any(|(id,v)|*id>8 || v.len()!=11 || v[7]>100 || v[9]>100 || v[10]>100) || game.road.field.motor>3 || game.road.field.mods.values().any(|m|*m>3){return Err(invalid());}
                                }
                                game.road.door=game.road.shut as u8 as f32;
                            }}
                    }
                    else {game.sidings=(0..game.parked.len()).map(|i|game.coupler()-i as f64*super::WAGON_SPACING as f64).collect();}
                    if game.sidings.len()!=game.parked.len() || !(0.0..=1.0).contains(&game.grit){return Err(invalid());}
                    for &i in game.closed.keys() {game.doors.insert(i,1.);}
                }
                let car=|i:u32| game.wagons.get(i as usize).or_else(||game.parked.get((u32::MAX-i) as usize));
                if game.closed.keys().any(|&i| !matches!(car(i),Some(Wagon::Cargo|Wagon::Shelter))) {return Err(invalid());}
                if !(0.0..=100.0).contains(&game.battery) || game.paint>=5 || game.trim>=5 || game.channel>=3
                    || !(0.0..=12.0).contains(&game.pressure)
                    || game.crops.iter().any(|(&i,p)| car(i)!=Some(&Wagon::Greenhouse)
                        || !(0.0..=60.0).contains(p)) { return Err(invalid()); }
            }
            if game.signal_site < 0 || game.signal_stage > 3 { return Err(invalid()); }
        }
        if !payload.is_empty() || game.dead() || game.aboard && game.mounted.is_some()
            || !(0.0..DAY_LENGTH).contains(&game.day_clock) || !(0.0..112.0).contains(&game.storm_clock)
        {
            return Err(invalid());
        }
        if legacy && !game.aboard { game.realign_legacy_position(); }
        // Keep existing trips on their original track when they already entered a junction.
        if game.signal_stage < 2 {
            let at=game.origin+game.train.ceil() as i64;
            if at<225 && game.signal_stage==0 {game.signal_site=404;}
            else if game.signal_site==0 || at>game.signal_site+18 ||
                (at>=game.signal_site-179 && game.signal_site!=404 && game.signal_stage==1
                && game.route_choices.get(&((game.signal_site-404)/760))!=Some(&Route::Story)) {
                game.signal_site=404+((at-224+2279)/2280)*2280;
                game.signal_stage=0;
            }
        }
        Ok(game)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::{Fork, Furniture};

    #[test]
    fn story_route_survives_reload_and_legacy_saves(){
        let mut g=Game::with_seed(7);
        g.signal_site=2684;g.train=80.;g.fuel=17.;
        let early=Game::decode(&g.encode()).unwrap();
        assert_eq!((early.signal_site,early.fuel),(404,17.));
        g.train=2400.;
        let mut later=Game::decode(&g.encode()).unwrap();
        later.update(0.01,0.,0.);
        later.train=2530.;
        let reloaded=Game::decode(&later.encode()).unwrap();
        assert_eq!(reloaded.signal_site,2684);
        assert_eq!(reloaded.chosen_route(reloaded.fork_at(2530.)),Route::Story);
        g.train=3100.;g.signal_stage=3;
        assert_eq!(Game::decode(&g.encode()).unwrap().signal_site,2684);
    }

    #[test]
    fn rare_radio_respects_story_and_save() {
        let seed=(0u64..10000).find(|n|crate::game::mix_seed((n+1)^0x1077)%50==0).unwrap();
        let mut g=Game::with_seed(seed);
        g.channel=2;g.broadcast=15.;g.radio_time=2.;g.radio=crate::story::SIGNAL.into();
        g.journey_tick(0.05,0.);
        assert_eq!(g.radio,crate::story::SIGNAL);
        assert_eq!(g.radio_roll,0);
        g.radio_time=0.;g.journey_tick(0.05,0.);
        assert_eq!(g.radio,crate::game::SECRET_FM);
        assert!((g.radio_time-24.7).abs()<0.05);
        let mut restored=Game::decode(&g.encode()).unwrap();
        assert_eq!((restored.radio_roll,restored.secret_wait),(1,300.));
        restored.radio_roll=0;restored.broadcast=15.;restored.radio_time=0.;
        restored.journey_tick(0.05,0.);
        assert_ne!(restored.radio,crate::game::SECRET_FM);
    }

    #[test]
    fn parked_cars_keep_their_contents() {
        let mut g=Game::with_seed(11);
        g.wagons=vec![Wagon::Greenhouse,Wagon::Shelter,Wagon::Flatbed];
        g.crops.insert(0,39.);
        g.closed.insert(1,true);
        g.furniture_on_wagons.insert(1,1<<Furniture::Chair.code());
        g.furniture_poses.insert((1,Furniture::Chair.code()),Furniture::Chair.default_pose());
        g.yard_key(19);
        g.yard_key(25);
        assert_eq!(g.crops[&1],39.);
        g.yard_key(10);
        g.yard=Some(0);
        g.yard_key(10);
        let mut saved=Game::decode(&g.encode()).unwrap();
        assert_eq!(saved.wagons,[Wagon::Flatbed]);
        saved.journey_tick(2.,0.);
        saved.yard=Some(2);
        saved.yard_key(10);
        saved.yard=Some(2);
        saved.yard_key(10);
        assert_eq!(saved.crops[&2],39.);
        assert!(saved.has_wagon_furniture(1,Furniture::Chair));
        assert!(saved.furniture_poses.contains_key(&(1,Furniture::Chair.code())));
        assert!(saved.closed.contains_key(&1));
    }

    #[test]
    fn v14_and_field_saves(){
        let mut g=Game::with_seed(7);
        let mut bytes=g.encode();
        bytes.truncate(bytes.len()-48-4);
        checksum(&bytes).write(&mut bytes);
        assert_eq!(Game::decode(&bytes).unwrap().road.field.motor,0);
        g.road.field.motor=2;g.road.field.mods.insert(0,3);
        g.road.field.car=Some((22.,144.));
        let v=Game::decode(&g.encode()).unwrap();
        assert_eq!(v.road.field.motor,2);assert_eq!(v.road.field.mods[&0],3);
        assert_eq!(v.road.field.car,Some((22.,144.)));
    }
    #[test]
    fn journey_and_pre_journey_saves() {
        let mut game=Game::with_seed(11);
        let mut old=game.encode();
        old.truncate(old.len()-4-4-2-3-4-4-1-12-13-12-31-48);
        checksum(&old).write(&mut old);
        assert_eq!(Game::decode(&old).unwrap().battery,85.);
        game.wagons.push(Wagon::Greenhouse);
        game.crops.insert(0,39.);
        game.school_seen=true;
        game.battery=44.;
        game.channel=2;
        game.paint=3;
        game.trim=4;
        let saved=Game::decode(&game.encode()).unwrap();
        assert_eq!((saved.battery,saved.channel,saved.paint,saved.trim),(44.,2,3,4));
        assert_eq!(saved.crops[&0],39.);
        assert!(saved.school_seen);
        let mut prior = game.encode();
        prior.truncate(prior.len()-5-12-13-12-31-48);
        checksum(&prior).write(&mut prior);
        assert!(!Game::decode(&prior).unwrap().school_seen);
    }

    #[test]
    fn existing_junctions_are_kept_and_new_ones_are_sparse() {
        let mut game = Game::with_seed(11);
        let active = Fork::new(0, 1);
        game.train = active.start + 100.0;
        game.route_choices.insert(1, Route::Depot);
        let mut bytes = DENSE_HEADER.to_vec();
        save_fields!(encode, game, &mut bytes);

        checksum(&bytes).write(&mut bytes);
        let loaded = Game::decode(&bytes).unwrap();
        assert_eq!(loaded.train_x(), active.track_x(game.train, Route::Depot));
        assert_eq!(loaded.track_x(Fork::new(0, 2).start + 100.0), 0.0);
        assert_ne!(loaded.track_x(Fork::new(0, 3).start + 100.0), 0.0);
        assert_eq!(Game::decode(&loaded.encode()).unwrap().dense_forks_through, 1);
    }

    #[test]
    fn legacy_save_restores_player_beside_relocated_train() {
        let mut game = Game::with_seed(11);
        game.train = 280.0;
        game.z = game.train;
        game.x = -5.4;
        game.aboard = false;
        let mut bytes = LEGACY_HEADER.to_vec();
        save_fields!(encode, game, &mut bytes);

        checksum(&bytes).write(&mut bytes);
        let restored = Game::decode(&bytes).unwrap();
        assert_eq!(restored.train, 280.0);
        assert!((restored.x - restored.train_x() - 2.6).abs() < 0.001);
    }

    #[test]
    fn restores_run_state_and_rejects_damaged_data() {
        let mut game = Game::with_seed(23);
        game.origin = 3040;
        game.train = 140.0;
        game.wagons = vec![Wagon::Cargo, Wagon::Shelter];
        game.wood = 17;
        game.cargo_metal = 22;
        game.open_stations.insert(3);
        game.cleared_tunnels.insert(0);
        game.cooling_remaining = 320.0;
        game.fuel_patch_remaining = 124.0;
        game.looted.insert(17);
        game.route_choices.insert(4, Route::Depot);
        game.furniture_stock = (2, 1);
        game.furniture_on_wagons.insert(1, 1 << Furniture::Cupboard.code());
        let mut pose = Furniture::Cupboard.default_pose();
        pose.rotation = [0.3, 0.5, 0.7];
        game.furniture_poses.insert((1, Furniture::Cupboard.code()), pose);
        game.extra_furniture.insert(Furniture::Chair.code(), 2);
        game.parked_horses.insert(3, (20.0, 675.0));
        let encoded = game.encode();
        let recovered = Game::decode(&encoded).unwrap();
        assert_eq!(recovered.cleared_tunnels, game.cleared_tunnels);
        assert_eq!(recovered.cooling_remaining, 320.0);
        assert_eq!(recovered.fuel_patch_remaining, 124.0);
        let mut sparse = SPARSE_HEADER.to_vec();
        save_fields!(encode, game, &mut sparse);
        game.dense_forks_through.write(&mut sparse);
        checksum(&sparse).write(&mut sparse);
        assert!(Game::decode(&sparse).unwrap().cleared_tunnels.is_empty());
        assert_eq!((recovered.loot_seed, recovered.distance(), recovered.wood), (23, 3180, 17));
        assert_eq!(recovered.wagons, game.wagons);
        assert!(recovered.has_wagon_furniture(1, Furniture::Cupboard));
        assert_eq!(recovered.furniture_pose(1, Furniture::Cupboard).rotation, pose.rotation);
        assert_eq!(recovered.furniture_count(Furniture::Chair), 2);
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

#[cfg(test)]
mod migration_checks {
    use super::*;
    #[test]
    fn five_slots_import_only_once() {
        let local = Slot::isolated().file.unwrap().with_extension("migration");
        fs::create_dir(&local).unwrap();
        let base = Slot::at(&local.join("DesertRail"));
        for i in 0..Slot::COUNT {
            let mut game = Game::new();
            game.day = 10 + i as u32;
            base.numbered(i).write(&game).unwrap();
        }
        fs::write(base.settings_path().unwrap(), b"settings").unwrap();
        let copy = Slot::import_once(&local).unwrap();
        for i in 0..Slot::COUNT {
            assert_eq!(copy.numbered(i).read().unwrap().unwrap().day, 10 + i as u32);
            assert_eq!(copy.numbered(i).modified(), base.numbered(i).modified());
        }
        assert_eq!(fs::read(copy.settings_path().unwrap()).unwrap(), b"settings");
        copy.numbered(2).delete().unwrap();
        assert!(Slot::import_once(&local).unwrap().numbered(2).read().unwrap().is_none());
        assert!(base.numbered(2).read().unwrap().is_some());
        fs::remove_dir_all(local).unwrap();
    }
    #[test]
    #[ignore = "requires a legacy save fixture"]
    fn copied_legacy() {
        let path = PathBuf::from(std::env::var_os("RAIL_VERIFY_LEGACY").unwrap());
        let original = Slot::at(&path.join("DesertRail")).read().unwrap().unwrap();
        let imported = Slot::import_once(&path).unwrap().read().unwrap().unwrap();
        assert_eq!(Summary::from(&original), Summary::from(&imported));
    }
}
