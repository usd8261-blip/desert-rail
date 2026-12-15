use crate::game::save::Slot;

// Slots are shared by gameplay, the train controls and the multiplayer client.
pub const DEFAULT_KEYS:[u8;52]=[
    27,1,69,32,49,50,65,68,88,84,13,87,82,67,76,71,80,79,77,66,70,72,38,40,37,39,
    86,81,73,9,74,75,85,117,118,119,120,51,52,53,54,55,56,57,48,89,115,112,78,83,113,114
];
pub const GROUPS:[(&str,&[(usize,&str)]);4]=[
    ("Движение",&[(11,"Вперёд / тяга"),(49,"Назад / тормоз"),(6,"Влево / ветка к воде"),(7,"Вправо / ветка к складу"),(3,"Прыжок"),(2,"Действие / посадка"),(27,"Осмотр / лифт вверх"),(12,"Поворот / лифт вниз"),(1,"Огонь"),(8,"Сон / пробуждение")]),
    ("Поезд",&[(13,"Вид из кабины"),(26,"Задний ход"),(21,"Гудок"),(20,"Двери"),(32,"Окна"),(14,"Освещение"),(15,"Генератор"),(19,"Управление составом"),(9,"Радио"),(18,"Канал радио"),(16,"Цвет локомотива"),(17,"Цвет вагонов")]),
    ("Выживание",&[(28,"Рюкзак"),(29,"Карта"),(30,"Фонарь"),(31,"Батарейка"),(4,"Поесть"),(5,"Попить"),(37,"Костёр / готовка"),(38,"Баррикада"),(39,"Верхний ярус"),(40,"Прожектор"),(41,"Улучшить двигатель"),(42,"Автомобиль")]),
    ("Команда",&[(50,"Голос рядом"),(51,"Рация"),(43,"Передать управление"),(44,"Поднять товарища"),(45,"Передать вещь"),(48,"Положить / подобрать")])
];

pub fn name(k:u8)->String{
    match k{
        1=>"ЛКМ",2=>"ПКМ",4=>"СКМ",5=>"Мышь 4",6=>"Мышь 5",8=>"Back",9=>"Tab",
        13=>"Enter",16=>"Shift",17=>"Ctrl",27=>"Esc",32=>"Пробел",33=>"PgUp",34=>"PgDn",
        35=>"End",36=>"Home",37=>"←",38=>"↑",39=>"→",40=>"↓",45=>"Ins",46=>"Del",
        48..=57|65..=90=>return (k as char).to_string(),
        96..=105=>return format!("Num {}",k-96),112..=123=>return format!("F{}",k-111),
        186=>";",187=>"=",188=>",",189=>"-",190=>".",191=>"/",192=>"`",219=>"[",220=>"\\",221=>"]",222=>"'",
        _=>""
    }.into()
}
fn allowed(k:u8)->bool{
    !matches!(k,13|27|112|115|117..=120) && !name(k).is_empty()
}
pub fn action(i:usize)->&'static str{
    GROUPS.iter().flat_map(|(_,rows)|rows.iter()).find(|row|row.0==i).map_or("",|r|r.1)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Video {
    pub mirrors:bool, pub reflections:bool, pub rays:bool, pub puddles:bool,
    pub particles:bool, pub drops:bool, pub lightning:bool, pub mist:bool,
    pub vignette:bool, pub grain:bool,
    pub brightness:u8, pub contrast:u8, pub saturation:u8,
}
impl Default for Video {
    fn default()->Self{
        Self{mirrors:true,reflections:true,rays:true,puddles:true,particles:true,drops:true,
            lightning:true,mist:true,vignette:true,grain:true,brightness:10,contrast:10,saturation:10}
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    pub video:Video,
    pub distance:u8,pub effects:bool,pub shadows:bool,pub music:u8,pub sound:u8,
    pub sensitivity:u8,pub invert:bool,pub fov:u8,pub tips:bool,pub aim:bool,
    pub dialogue:u8,pub chat:u8,pub master:u8,pub mic:bool,pub title_motion:bool,
    pub keys:[u8;52],
}
impl Default for Settings {
    fn default()->Self{
        Self{video:Video::default(),distance:2,effects:true,shadows:true,music:2,sound:4,sensitivity:10,invert:false,
            fov:62,tips:true,aim:true,dialogue:4,chat:4,master:5,mic:true,title_motion:true,keys:DEFAULT_KEYS}
    }
}
impl Settings {
    pub fn preset(&mut self,level:usize){
        self.distance=level.min(2) as u8;
        self.effects=level>0;
        self.shadows=level>0;
        let v=&mut self.video;
        v.mirrors=level>=2;
        v.reflections=level>=2;
        v.rays=level>=2;
        v.puddles=level>0;
        v.particles=level>0;
        v.drops=level>0;
    }
    pub fn matches_preset(self,level:usize)->bool{
        let mut candidate=self;
        candidate.preset(level);
        candidate==self
    }
    pub fn key_text(&self,token:&str)->String{
        let vk=match token{
            "ЛКМ"=>1,"Пробел"=>32,"Tab"=>9,"F2"=>113,"F3"=>114,
            "WASD"=>return [11,6,49,7].map(|i|self.binding(i)).join(if [11,6,49,7].iter().all(|&i|self.keys[i]==DEFAULT_KEYS[i]){""}else{" "}),
            _ if token.len()==1=>token.as_bytes()[0],
            _=>return token.into(),
        };
        DEFAULT_KEYS.iter().position(|k|*k==vk).map_or_else(||token.into(),|i|self.binding(i))
    }
    // Only game prompts use this formatter. Do not treat item counts as hotkeys.
    pub fn hint(&self,text:&str)->String{
        if self.keys==DEFAULT_KEYS{return text.into();}
        let mut result=String::new();
        let mut start=0;
        for (index,ch) in text.char_indices().chain(std::iter::once((text.len(),' '))){
            if ch.is_alphanumeric(){continue;}
            let word=&text[start..index];
            if !word.is_empty(){
                let number=word.bytes().all(|v|v.is_ascii_digit());
                let suffix=text[index..].trim_start();
                let shortcut=["Выйти","Сесть","Ремонт","Баррикада","Приготовить","выйти","вернуть","помочь","разобрать","приготовить"].iter().any(|s|suffix.starts_with(s));
                if !number || shortcut{result.push_str(&self.key_text(word));}else{result.push_str(word);}
            }
            if index<text.len(){result.push(ch);}
            start=index+ch.len_utf8();
        }
        result
    }
    pub fn focal_scale(&self)->f32{31_f32.to_radians().tan()/(self.fov as f32*0.5).to_radians().tan()}
    pub fn binding(&self,i:usize)->String{name(self.keys[i])}
    pub fn conflict(&self,i:usize,key:u8)->Result<Option<usize>,&'static str>{
        if action(i).is_empty() || !allowed(key){return Err("Клавиша недоступна. Выберите другую.");}
        Ok(self.keys.iter().enumerate().position(|(j,&k)|i!=j && key==k && !action(j).is_empty()))
    }
    pub fn assign(&mut self,i:usize,key:u8)->Result<(),&'static str>{
        if let Some(j)=self.conflict(i,key)?{self.keys[j]=self.keys[i];}
        self.keys[i]=key;
        Ok(())
    }
    pub fn load(slot:&Slot)->Self{
        slot.settings_path().and_then(|path|std::fs::read(path).ok()).and_then(|b|Self::decode(&b)).unwrap_or_default()
    }
    fn decode(b:&[u8])->Option<Self>{
        let &[version,d @ 0..=3,e @ 0..=1,s @ 0..=1,m @ 0..=5,v @ 0..=5,ref rest @ ..]=b else{return None;};
        let mut cfg=Self{distance:d,effects:e!=0,shadows:s!=0,music:m,sound:v,dialogue:v,chat:v,..Self::default()};
        cfg.video.reflections=cfg.effects;
        cfg.video.rays=cfg.effects;
        cfg.video.particles=cfg.effects;
        if version==1 && rest.is_empty(){return Some(cfg);}
        if version!=2 && version!=3{return None;}
        let &[sens @ 1..=30,inv @ 0..=1,fov @ 50..=100,tips @ 0..=1,aim @ 0..=1,
            dialog @ 0..=5,chat @ 0..=5,master @ 0..=5,mic @ 0..=1,motion @ 0..=1,ref keys @ ..]=rest else{return None;};
        let (bindings,extra)=keys.split_at_checked(DEFAULT_KEYS.len())?;
        cfg.keys=bindings.try_into().ok()?;
        if version==3{
            let &[a,b,c,d,e,f,g,h,i,j,brightness @ 5..=15,contrast @ 5..=15,saturation @ 5..=15]=extra else{return None;};
            if extra[..10].iter().any(|&v|v>1){return None;}
            cfg.video=Video{mirrors:a!=0,reflections:b!=0,rays:c!=0,puddles:d!=0,particles:e!=0,
                drops:f!=0,lightning:g!=0,mist:h!=0,vignette:i!=0,grain:j!=0,brightness,contrast,saturation};
        }else if !extra.is_empty(){return None;}
        for (i,&k) in cfg.keys.iter().enumerate(){
            if action(i).is_empty(){if k!=DEFAULT_KEYS[i]{return None;}}
            else if cfg.conflict(i,k).ok()?.is_some(){return None;}
        }
        Some(Self{sensitivity:sens,invert:inv!=0,fov,tips:tips!=0,aim:aim!=0,dialogue:dialog,chat,
            master,mic:mic!=0,title_motion:motion!=0,..cfg})
    }
    pub fn store(self,slot:&Slot)->std::io::Result<()>{
        let path=slot.settings_path().ok_or_else(||std::io::Error::other("Settings directory unavailable"))?;
        if let Some(parent)=path.parent(){std::fs::create_dir_all(parent)?;}
        let mut bytes=vec![3,self.distance,self.effects as u8,self.shadows as u8,self.music,self.sound,
            self.sensitivity,self.invert as u8,self.fov,self.tips as u8,self.aim as u8,self.dialogue,
            self.chat,self.master,self.mic as u8,self.title_motion as u8];
        bytes.extend(self.keys);
        let v=self.video;
        bytes.extend([v.mirrors,v.reflections,v.rays,v.puddles,v.particles,v.drops,v.lightning,v.mist,v.vignette,v.grain].map(u8::from));
        bytes.extend([v.brightness,v.contrast,v.saturation]);
        std::fs::write(path,bytes)
    }
    pub fn draw_distance(self)->f32{[100.,175.,270.,400.][self.distance as usize]}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn video_profiles_and_old_keys(){
        let mut old=vec![2,1,0,1,3,2,10,0,62,1,1,4,4,5,1,1];
        old.extend(DEFAULT_KEYS);
        let mut s=Settings::decode(&old).unwrap();
        assert!(!s.video.reflections);
        s.assign(2,81).unwrap();
        s.video.brightness=13;
        s.video.lightning=false;
        for i in 0..3{
            s.preset(i);
            assert!(s.matches_preset(i));
            assert_eq!((s.keys[2],s.video.brightness,s.video.lightning),(81,13,false));
        }
        old[0]=3;
        assert!(Settings::decode(&old).is_none());
    }
    #[test]fn migrate_and_rebind(){
        let mut s=Settings::decode(&[1,1,0,1,3,2]).unwrap();
        assert_eq!((s.distance,s.music,s.dialogue),(1,3,2));
        assert_eq!(s.conflict(2,81),Ok(Some(27)));
        s.assign(2,81).unwrap();assert_eq!(s.keys[27],69);
        s.assign(11,38).unwrap();s.assign(50,5).unwrap();
        assert!(s.assign(2,27).is_err());
        assert_eq!(s.hint("E — действие / Q осмотр"),"Q — действие / E осмотр");
        s.assign(38,90).unwrap();
        assert_eq!(s.hint("4  Баррикада · 4 металла"),"Z  Баррикада · 4 металла");
        let slot=Slot::isolated();s.store(&slot).unwrap();
        assert_eq!(s,Settings::load(&slot));std::fs::remove_file(slot.settings_path().unwrap()).unwrap();
    }
}