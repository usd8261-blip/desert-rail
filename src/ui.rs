use crate::{
    Handle, Point,
    game::{Game, save::{Slot, Summary}},
    render::{Color, label, label_width, rect},
    route::{Furniture, Wagon},
    settings::Settings,
};

use crate::render::{tile,fit,mark};
const PAPER:Color=[244,247,246];
const MUTE:Color=[167,187,201];
const PANEL:Color=[19,29,39];
include!("prologue.rs");
const WELL:Color=[34,48,62];
const LINE:Color=[54,71,84];
const GOLD:Color=[255,171,90];
const TEAL:Color=[113,222,204];
const RED:Color=[250,130,119];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Title,
    Intro,
    ConfirmNew,
    ConfirmDelete,
    SaveAs, ConfirmCopy(usize),
    Playing,
    Pause,
    Settings,
    Craft,
    Furnish(u32),
    Cargo,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Select(usize), SaveAs, Destination(usize), ConfirmCopy(usize),
    Continue, New, Delete, Join, Quit, ConfirmNew, ConfirmDelete, Close, Save, ToTitle, StartJourney,
    WagonsTab, FurnitureTab, Wagon(Wagon), Furniture(Furniture), Build, Place(Furniture), Edit(Furniture),
    Store, Take, Settings, Adjust(Setting, i8),Tab(usize),Video(usize),Preset(usize),Group(usize),Bind(usize),Reset,
}

include!("preferences.rs");

#[derive(Clone, Copy)]
enum SaveState { Empty, Ready(Summary), Damaged }

impl SaveState{
    fn description(self)->String{
        match self{
            Self::Ready(a)=>format!("День {}  ·  {:.2} км  ·  Вагонов {}",a.day,a.distance as f64/1000.,a.wagons),
            Self::Empty=>"Свободен".into(),
            Self::Damaged=>"Сохранение не читается".into()
        }
    }
}

pub struct Ui {
    pub page: Page,
    pub intro_elapsed: f32,
    pub village_scene: Option<f32>,
    pub recording_time: f32,
    pub settings: Settings,
    settings_return: Page,
    tab:usize,video_page:usize,group:usize,pub binding:Option<usize>,swap:Option<u8>,
    states:[SaveState;Slot::COUNT],
    selected:usize,
    pub status: String,
    pub direct: Option<String>,
    pub vpn_error: String,
    pub room: String,
    pub profile:u8,pub seats:usize,pub help:bool,pub title_time:f32,
    pub mouse: Point,
    wagon: Wagon,
    furniture: Furniture,
    furniture_tab: bool,
}

impl Ui {
    pub fn new(slot: &Slot) -> Self {
        let mut ui = Self::playing();
        ui.page = Page::Title;
        ui.settings = Settings::load(slot);
        ui.refresh(slot);
        ui.selected=(0..Slot::COUNT).filter(|&i|matches!(ui.states[i],SaveState::Ready(_)))
            .max_by_key(|&i|slot.numbered(i).modified()).unwrap_or(0);
        ui
    }

    pub fn playing() -> Self {
        Self {
            page: Page::Playing, intro_elapsed: 0.0, states:[SaveState::Empty;Slot::COUNT], selected:0, status: String::new(),
            direct: None, vpn_error: String::new(), room: String::new(),profile:0,seats:4,help:false,title_time:0.,
            village_scene: None, recording_time: 0.0,
            settings: Settings::default(), settings_return: Page::Title,tab:0,video_page:0,group:0,binding:None,swap:None,
            mouse: Point { x: -1, y: -1 }, wagon: Wagon::Flatbed, furniture: Furniture::Table,
            furniture_tab: false,
        }
    }

    pub fn open(&mut self, page: Page, game: &Game) {
        self.page = page;
        if page == Page::Title { self.village_scene = None; self.recording_time = 0.0; }
        self.status.clear();
        if page == Page::Craft {
            self.wagon = game.recipe;
            self.furniture_tab = false;
        }
    }

    pub fn escape(&mut self, game: &Game) {
        match self.page {
            Page::Playing => self.open(Page::Pause, game),
            Page::Intro => self.open(Page::Playing, game),
            Page::Settings => self.open(self.settings_return, game),
            Page::SaveAs=>self.open(Page::Pause,game),
            Page::ConfirmCopy(_)=>self.open(Page::SaveAs,game),
            Page::Pause | Page::Craft | Page::Furnish(_) | Page::Cargo => self.open(Page::Playing, game),
            Page::ConfirmNew | Page::ConfirmDelete => self.open(Page::Title, game),
            Page::Title => {}
        }
    }

    pub fn has_active_journey(&self) -> bool {
        let page = if self.page == Page::Settings { self.settings_return } else { self.page };
        !matches!(page, Page::Title | Page::ConfirmNew | Page::ConfirmDelete)
    }

    pub fn refresh(&mut self, slot: &Slot) {
        self.states=std::array::from_fn(|i|match slot.numbered(i).read() {
            Ok(Some(game)) => SaveState::Ready(Summary::from(&game)),
            Ok(None) => SaveState::Empty,
            Err(_) => SaveState::Damaged,
        });
    }

    pub fn save(&mut self, game: &Game, slot: &Slot, manual: bool) -> bool {
        if game.road.net==2 {return false;}
        match slot.numbered(self.selected).write(game) {
            Ok(()) => {
                self.states[self.selected] = SaveState::Ready(Summary::from(game));
                if manual { self.status = format!("Рейс сохранён в слот {}.",self.selected+1); }
                true
            }
            Err(_) => {
                self.status = "Не удалось записать сохранение.".into();
                false
            }
        }
    }

    fn save_as(&mut self,game:&Game,slot:&Slot,i:usize){
        let old=self.selected;
        self.selected=i;
        if self.save(game,slot,true){self.page=Page::Pause;}else{self.selected=old;}
    }

    fn start_new(&mut self, game: &mut Game, slot: &Slot) {
        let mut fresh = Game::new();
        fresh.day_clock = 3.0;
        if self.save(&fresh, slot, false) {
            *game = fresh;
            self.intro_elapsed = 0.0;
            self.open(Page::Intro, game);
        }
    }

    pub fn apply(&mut self, choice: Choice, game: &mut Game, slot: &Slot) -> bool {
        match choice {
            Choice::Select(i) if self.page==Page::Title && i<Slot::COUNT=>{
                self.selected=i;self.status.clear();
            }
            Choice::SaveAs if self.page==Page::Pause=>{
                self.refresh(slot);self.open(Page::SaveAs,game);
            }
            Choice::Destination(i) if self.page==Page::SaveAs && i<Slot::COUNT=>{
                self.refresh(slot);
                if matches!(self.states[i],SaveState::Empty){
                    self.save_as(game,slot,i);
                }else{self.open(Page::ConfirmCopy(i),game);}
            }
            Choice::ConfirmCopy(i) if self.page==Page::ConfirmCopy(i)=>self.save_as(game,slot,i),
            Choice::Select(_)|Choice::Destination(_)|Choice::ConfirmCopy(_)|Choice::SaveAs=>{},
            Choice::Continue => match slot.numbered(self.selected).read() {
                Ok(Some(saved)) => { *game = saved; self.open(Page::Playing, game); }
                _ => { self.refresh(slot); self.status = "Не удалось загрузить сохранение.".into(); }
            },
            Choice::New=>{
                self.refresh(slot);
                if matches!(self.states[self.selected],SaveState::Empty){self.start_new(game,slot);}
                else{self.open(Page::ConfirmNew,game);}
            }
            Choice::ConfirmNew => self.start_new(game,slot),
            Choice::Delete => self.open(Page::ConfirmDelete, game),
            Choice::ConfirmDelete => {
                if slot.numbered(self.selected).delete().is_ok() {
                    self.states[self.selected] = SaveState::Empty;
                    self.page = Page::Title;
                    self.status = "Сохранение удалено.".into();
                } else {
                    self.status = "Не удалось удалить сохранение.".into();
                }
            }
            Choice::Join=>{self.direct=Some(String::new());self.vpn_error.clear();}
            Choice::Quit => return false,
            Choice::StartJourney => self.open(Page::Playing, game),
            Choice::Settings => {
                self.tab=0;self.video_page=0;self.binding=None;self.swap=None;
                self.settings_return = self.page;
                self.open(Page::Settings, game);
            }
            Choice::Video(i)=>{self.video_page=i;self.status.clear();}
            Choice::Preset(i)=>{self.settings.preset(i);self.persist(slot,"");}
            Choice::Tab(i)=>{self.tab=i;self.status.clear();}
            Choice::Group(i)=>{self.group=i;self.status.clear();}
            Choice::Bind(i)=>{
                self.binding=Some(i);self.swap=None;
                self.status=format!("{}   ·   Нажми новую кнопку или Esc для отмены",action(i));
            }
            Choice::Reset=>{
                if self.tab==3{self.settings.keys=DEFAULT_KEYS;}
                else{
                    let d=Settings::default();let s=&mut self.settings;
                    match self.tab{
                        0=>{s.video=d.video;s.distance=d.distance;s.effects=d.effects;s.shadows=d.shadows;s.title_motion=d.title_motion;}
                        1=>{s.music=d.music;s.sound=d.sound;s.master=d.master;s.chat=d.chat;s.dialogue=d.dialogue;s.mic=d.mic;}
                        _=>{s.fov=d.fov;s.sensitivity=d.sensitivity;s.invert=d.invert;s.tips=d.tips;s.aim=d.aim;}
                    }
                }
                self.persist(slot,"Значения по умолчанию восстановлены.");
            }
            Choice::Adjust(setting, step) => {
                setting.change(&mut self.settings, step);
                self.status = if self.settings.store(slot).is_ok() { String::new() }
                    else { "Не удалось записать настройки.".into() };
            }
            Choice::Close => self.escape(game),
            Choice::Save => { self.save(game, slot, true); }
            Choice::ToTitle => {
                if self.save(game, slot, false) { self.open(Page::Title, game); }
            }
            Choice::WagonsTab => { self.furniture_tab = false; self.status.clear(); }
            Choice::FurnitureTab => { self.furniture_tab = true; self.status.clear(); }
            Choice::Wagon(wagon) => { self.wagon = wagon; self.status.clear(); }
            Choice::Furniture(furniture) => { self.furniture = furniture; self.status.clear(); }
            Choice::Build => {
                let built = if self.furniture_tab { game.craft_furniture(self.furniture) } else { game.craft(self.wagon) };
                self.status = if !built { "Не удалось изготовить." }
                    else if self.furniture_tab { "Мебель в рюкзаке. Поставь её на платформе или в крытом вагоне." }
                    else { "Вагон прицеплен к поезду." }.into();
            }
            Choice::Place(furniture) => {
                if let Page::Furnish(index) = self.page && game.place_furniture(index, furniture) {
                    self.status = format!("{} установлен.", furniture.label());
                }
            }
            Choice::Edit(furniture) => {
                if let Page::Furnish(index) = self.page && game.begin_furniture_edit(index, furniture) {
                    self.open(Page::Playing, game);
                }
            }
            Choice::Store => game.move_cargo(true),
            Choice::Take => game.move_cargo(false),
        }
        true
    }

    pub fn default_title_choice(&self) -> Option<Choice> {
        match self.states[self.selected] {
            SaveState::Ready(_) => Some(Choice::Continue),
            SaveState::Empty => Some(Choice::New),
            SaveState::Damaged => None,
        }
    }

    pub fn hovered(&self, w: i32, h: i32, game: &Game) -> Option<Choice> {
        buttons(self, w, h, game).into_iter()
            .find(|button| button.enabled && button.bounds.contains(self.mouse))
            .map(|button| button.choice)
    }
}

#[derive(Clone, Copy)]
struct BoxRect { x: i32, y: i32, w: i32, h: i32 }

impl BoxRect {
    fn contains(self, point: Point) -> bool {
        (self.x..self.x + self.w).contains(&point.x) && (self.y..self.y + self.h).contains(&point.y)
    }

    fn fill(self, dc: Handle, color: Color) { tile(dc, self.x, self.y, self.w, self.h,10,color); }
}

struct Button {
    bounds: BoxRect,
    choice: Choice,
    label: &'static str,
    enabled: bool,
    emphasized: bool,
}

fn panel(page: Page, w: i32, h: i32) -> BoxRect {
    let (width, height) = if page==Page::Settings{(740,500)} else if page == Page::Craft { (740, 466) }
        else if page == Page::Title { (382, 498) }
        else if page==Page::SaveAs { (552,470) }
        else if matches!(page, Page::Furnish(_) | Page::Settings | Page::Pause) { (495, 435) }
        else { (495, 390) };
    let width = width.min(w - 40).max(1);
    let x = if page == Page::Title { (w / 16).clamp(16, 94) } else { (w - width) / 2 };
    BoxRect { x, y: ((h - height) / 2).max(12), w: width, h: height }
}

fn buttons(ui: &Ui, w: i32, h: i32, game: &Game) -> Vec<Button> {
    let frame = panel(ui.page, w, h);
    let mut list = Vec::new();
    let mut button = |choice, title, enabled, emphasized, x, y, width, height| {
        let bounds = BoxRect { x: frame.x + x, y: frame.y + y, w: width, h: height };
        list.push(Button { bounds, choice, label: title, enabled, emphasized });
    };
    let width = frame.w - 56;
    let mut row = |choice, text, enabled, emphasized, y| button(choice, text, enabled, emphasized, 28, y, width, 43);
    match ui.page {
        Page::Playing | Page::Intro => {}
        Page::Title => {
            let ready=matches!(ui.states[ui.selected], SaveState::Ready(_));
            if ready{row(Choice::Continue,"Продолжить рейс",true,true,216);}
            row(Choice::New,"Новый рейс",true,!ready,if ready{267}else{216});
            row(Choice::Join,"Игра по сети",true,false,if ready{318}else{267});
            row(Choice::Settings,"Настройки",true,false,if ready{369}else{318});
            for i in 0..Slot::COUNT{
                button(Choice::Select(i),"",true,false,28+i as i32*66,137,61,35);
            }
            let y=if ready{420}else{369};
            if !matches!(ui.states[ui.selected],SaveState::Empty){
                button(Choice::Delete,"Удалить рейс",true,false,28,y,width*3/5-4,36);
                button(Choice::Quit,"Выход",true,false,28+width*3/5+4,y,width*2/5-4,36);
            }else{button(Choice::Quit,"Выход",true,false,28,y,width,38);}
        }
        Page::Pause => {
            row(Choice::Close, "Продолжить рейс", true, true, 144);

            row(Choice::ToTitle, "Сохранить и выйти в меню", true, false, 248);
            row(Choice::Settings, "Настройки", true, false, 300);
            row(Choice::Quit, "Выйти из игры", true, false, 352);
            button(Choice::Save,"Сохранить",true,false,28,196,width/2-4,43);
            button(Choice::SaveAs,"Сохранить как…",true,false,32+width/2,196,width/2-4,43);
        }
        Page::SaveAs=>{
            for i in 0..Slot::COUNT{
                button(Choice::Destination(i),"",i!=ui.selected,false,28,122+i as i32*51,width,45);
            }
            button(Choice::Close,"Назад",true,false,28,389,width,40);
        }
        Page::ConfirmCopy(i)=>{
            row(Choice::ConfirmCopy(i),"Заменить сохранение",true,true,183);
            row(Choice::Close,"Отмена",true,false,238);
        }
        Page::Settings => preferences_buttons(ui,&mut button),
        Page::ConfirmNew | Page::ConfirmDelete => {
            let is_new = ui.page == Page::ConfirmNew;
            row(if is_new { Choice::ConfirmNew } else { Choice::ConfirmDelete },
                if is_new { "Заменить и начать новый рейс" } else { "Удалить сохранение" }, true, true, 183);
            row(Choice::Close, "Отмена", true, false, 238);
        }
        Page::Craft => {
            button(Choice::WagonsTab, "Вагоны", true, !ui.furniture_tab, 28,112,132,34);
            button(Choice::FurnitureTab, "Мебель", true, ui.furniture_tab, 170,112,132,34);
            let wide = (width - 20) / 3;
            if ui.furniture_tab {
                for (i, furniture) in Furniture::ALL.into_iter().enumerate() {
                    button(Choice::Furniture(furniture), furniture.label(), true, false,
                        28 + (i % 3) as i32 * (wide + 10), 161 + (i / 3) as i32 * 103, wide, 92);
                }
            } else {
                for (i, wagon) in Wagon::ALL.into_iter().enumerate() {
                    let col = (width-18)/4;
                    button(Choice::Wagon(wagon), wagon.label(), true, false,
                        28 + (i % 4) as i32 * (col + 6), 161 + (i / 4) as i32 * 103, col, 92);
                }
            }
            let affordable = if ui.furniture_tab { game.can_craft_furniture(ui.furniture) } else { game.can_craft(ui.wagon) };
            button(Choice::Build, if affordable { "Изготовить" } else { "Мало материалов" },
                affordable, true, frame.w - 234, 386, 206, 44);
            button(Choice::Close, "Закрыть", true, false, 28, 386, 128, 44);
        }
        Page::Furnish(index) => {
            for (i, furniture) in Furniture::ALL.into_iter().enumerate() {
                let installed = game.has_wagon_furniture(index, furniture);
                let label = match (furniture, installed) {
                    (Furniture::Table, false) => "Поставить стол",
                    (Furniture::Cupboard, false) => "Поставить шкаф",
                    (Furniture::Chair, false) => "Поставить стул",
                    (Furniture::Chest, false) => "Поставить сундук",
                    (Furniture::Table, true) => "Переставить стол",
                    (Furniture::Cupboard, true) => "Переставить шкаф",
                    (Furniture::Chair, true) => "Переставить стул",
                    (Furniture::Chest, true) => "Переставить сундук",
                };
                let choice = if installed { Choice::Edit(furniture) } else { Choice::Place(furniture) };
                row(choice, label, installed || game.furniture_count(furniture) > 0, true, 146 + i as i32 * 51);
            }
            row(Choice::Close, "Закрыть", true, false, 362);
        }
        Page::Cargo => {
            let capacity = game.cargo_capacity();
            let can_store = (game.wood > 0 && game.cargo_wood < capacity) || (game.metal > 0 && game.cargo_metal < capacity);
            row(Choice::Store, "Убрать материалы на склад", can_store, true, 173);
            row(Choice::Take, "Забрать материалы", game.cargo_wood + game.cargo_metal > 0, false, 225);
            row(Choice::Close, "Закрыть", true, false, 277);
        }
    }
    list
}

fn center_label(dc: Handle, area: BoxRect, y: i32, size: i32, color: Color, text: &str) {
    let mut size=size;
    while size>11 && label_width(dc,size,text)>area.w-16{size-=1;}
    let width = label_width(dc, size, text);
    label(dc, area.x + (area.w - width) / 2, area.y + y, size, color, text);
}

fn draw_card(dc: Handle, ui: &Ui, game: &Game, button: &Button, (wood, metal): (u32, u32), description: &str, chosen: bool) {
    let area = button.bounds;
    area.fill(dc,if chosen{GOLD}else if area.contains(ui.mouse){TEAL}else{LINE});
    tile(dc,area.x+2,area.y+2,area.w-4,area.h-4,8,if chosen{[50,57,62]}else{WELL});
    if chosen{tile(dc,area.x+9,area.y+10,6,6,3,GOLD);}
    center_label(dc, area, 10, 17, PAPER, button.label);
    center_label(dc, area, 36, if area.w<185 {11} else {13}, MUTE, description);
    let affordable = game.wood >= wood && game.metal >= metal;
    center_label(dc, area, 63, 14, if affordable { TEAL } else { RED }, &format!("Доски {wood}  ·  Металл {metal}"));
}

pub fn draw(dc: Handle, w: i32, h: i32, game: &Game, ui: &Ui) {
    if ui.page == Page::Intro {
        draw_prologue(dc,w,h,ui.intro_elapsed);
        return;
    }
    let area = panel(ui.page, w, h);
    let (x, y) = (area.x + 28, area.y);
    if ui.page==Page::Title{
        rect(dc,0,0,w,h,[9,18,28]);
        mark(dc,x,y+1);
        label(dc,x+49,y+2,13,TEAL,"БЕСКОНЕЧНЫЙ РЕЙС");
        label(dc,x+49,y+19,12,MUTE,"ВЫЖИВАНИЕ    /    1–4 ИГРОКА");
        label(dc,x-3,y+40,43,PAPER,"ПЫЛЬНЫЙ");
        label(dc,x-3,y+79,43,GOLD,"ПЕРЕГОН");
        let (line,c)=match ui.states[ui.selected]{
            SaveState::Ready(a)=>(format!("День {}    /    {:.2} км    /    Вагонов {}",a.day,a.distance as f64/1000.,a.wagons),TEAL),
            SaveState::Empty=>("Свободен".into(),PAPER),
            SaveState::Damaged=>("Сохранение не читается".into(),RED)
        };
        fit(dc,x,y+182,area.w-56,15,c,&format!("Слот {}   ·   {line}",ui.selected+1));
        if w>780 && h>518{
            let version=format!("СБОРКА   {}",env!("CARGO_PKG_VERSION"));
            label(dc,w-label_width(dc,13,&version)-26,h-35,13,MUTE,&version);
        }
    }else{
        rect(dc,0,0,w,h,[7,14,21]);
        tile(dc,area.x-1,y-1,area.w+2,area.h+2,17,LINE);
        tile(dc,area.x,y,area.w,area.h,16,PANEL);
        let (group,title)=match ui.page{
            Page::Pause=>("ТЕКУЩИЙ РЕЙС","Пауза"),
            Page::SaveAs=>("СОХРАНЕНИЯ","Сохранить как…"),
            Page::ConfirmCopy(_)=>("СОХРАНЕНИЯ","Заменить сохранение?"),
            Page::Settings=>("ПАРАМЕТРЫ","Настройки"),
            Page::ConfirmNew=>("СОХРАНЕНИЕ","Начать новый рейс?"),
            Page::ConfirmDelete=>("СОХРАНЕНИЕ","Удалить сохранение?"),
            Page::Craft=>("МАСТЕРСКАЯ","Верстак"),
            Page::Furnish(_)=>("ИНТЕРЬЕР","Обстановка вагона"),
            Page::Cargo=>("МАТЕРИАЛЫ","Складской вагон"),
            _=>return
        };
        tile(dc,x,y+25,20,4,2,GOLD);
        label(dc,x+29,y+18,13,TEAL,group);
        label(dc,x,y+37,30,PAPER,title);
        tile(dc,area.x+area.w-68,y+20,40,23,6,WELL);
        label(dc,area.x+area.w-58,y+23,13,MUTE,"Esc");
    }
    match ui.page{
        Page::Title=>{}
        Page::SaveAs=>label(dc,x,y+86,15,MUTE,"После записи автосохранение перейдёт в выбранный слот."),
        Page::ConfirmCopy(i)=>{
            label(dc,x,y+94,16,PAPER,&format!("Слот {}   ·   {}",i+1,ui.states[i].description()));
            label(dc,x,y+126,15,RED,"Предыдущее содержимое этого слота будет удалено.");
        }
        Page::ConfirmNew | Page::ConfirmDelete => {
            fit(dc,x,y+88,area.w-56,16,PAPER,&format!("Слот {}   ·   {}",ui.selected+1,ui.states[ui.selected].description()));
            label(dc, x, y+124, 16, MUTE, if ui.page == Page::ConfirmNew {
                "Существующий рейс будет заменён."
            } else { "Прогресс этого рейса будет удалён." });
        }
        Page::Craft => {
            label(dc, x, y+83, 16, MUTE, &format!("В рюкзаке   Доски {}  ·  Металлолом {}", game.wood, game.metal));
        }
        Page::Furnish(index) => {
            label(dc, x, y+94, 16, TEAL, &format!("Вагон {}   ·   Мебель в рюкзаке: {}", index+1,
                Furniture::ALL.into_iter().map(|item| game.furniture_count(item).to_string()).collect::<Vec<_>>().join(" / ")));
            label(dc, x, y+117, 15, MUTE, "Изготовь мебель на верстаке или найди в доме.");
        }
        Page::Cargo => {
            let capacity = game.cargo_capacity();
            label(dc, x, y+96, 16, TEAL, &format!("На складе  ·  Доски {}/{capacity}  ·  Металл {}/{capacity}", game.cargo_wood, game.cargo_metal));
            label(dc, x, y+123, 16, MUTE, &format!("В рюкзаке  ·  Доски {}  ·  Металл {}", game.wood, game.metal));
        }
        Page::Pause => {
            tile(dc,x,y+93,area.w-56,35,8,WELL);
            label(dc, x + 12, y + 101, 15, TEAL, &format!("Слот {}  ·  День {}  ·  {:.2} км  ·  {:.1} л",
                ui.selected+1,game.day, game.distance() as f64 / 1000.0, game.fuel));
        }
        Page::Settings => preference_values(dc,ui,x,y),
        Page::Playing | Page::Intro => {}
    }
    for button in buttons(ui, w, h, game) {
        let bounds = button.bounds;
        match button.choice {
            Choice::Select(i)|Choice::Destination(i)=>{
                let active=i==ui.selected;
                let hovered=button.enabled && bounds.contains(ui.mouse);
                let color=match ui.states[i]{SaveState::Empty=>MUTE,SaveState::Ready(_)=>TEAL,SaveState::Damaged=>RED};
                bounds.fill(dc,if active{GOLD}else if hovered{[57,78,94]}else{WELL});
                let ink=if active{PANEL}else{PAPER};
                let a=bounds.x;let b=bounds.y;
                label(dc,a+12,b+(bounds.h-20)/2,15,ink,&format!("{:02}",i+1));
                let dot=if active{PANEL}else{color};
                tile(dc,a+40,b+bounds.h/2-4,9,9,5,dot);
                if matches!(ui.states[i],SaveState::Empty){tile(dc,a+42,b+bounds.h/2-2,5,5,3,if active{GOLD}else{WELL});}
                if ui.page==Page::SaveAs{
                    fit(dc,a+65,b+12,bounds.w-163,16,ink,&ui.states[i].description());
                    label(dc,a+bounds.w-89,b+13,14,ink,if active{"Текущий"}else{"Выбрать"});
                }
            }
            Choice::Bind(i)=>binding_row(dc,ui,bounds,i),
            Choice::Wagon(wagon) => draw_card(dc, ui, game, &button, wagon.recipe(), wagon.description(), ui.wagon == wagon),
            Choice::Furniture(furniture) => draw_card(dc, ui, game, &button, furniture.recipe(),
                &format!("В рюкзаке: {}", game.furniture_count(furniture)), ui.furniture == furniture),
            _ => {
                let hovered = button.enabled && bounds.contains(ui.mouse);
                let danger=matches!(button.choice,Choice::ConfirmDelete|Choice::Delete|Choice::ConfirmCopy(_));
                let primary=button.emphasized && !matches!(ui.page,Page::Furnish(_));
                let color=if !button.enabled{[26,37,48]}else if primary{
                    if danger{if hovered{[255,164,151]}else{RED}}else if hovered{[255,199,139]}else{GOLD}
                }else if hovered{[57,78,94]}else{WELL};
                tile(dc,bounds.x,bounds.y,bounds.w,bounds.h,9,color);
                let ink=if !button.enabled{[126,146,157]}else if primary{PANEL}else if danger{RED}else{PAPER};
                if ui.page==Page::Title && bounds.h==43{
                    label(dc,bounds.x+18,bounds.y+10,17,ink,button.label);
                    let suffix=if primary{"Enter   →"}else if button.choice==Choice::Join{"F9   →"}else{"→"};
                    label(dc,bounds.x+bounds.w-18-label_width(dc,15,suffix),bounds.y+11,15,if primary{ink}else{TEAL},suffix);
                }else{
                    center_label(dc,bounds,(bounds.h-21)/2,16,ink,button.label);
                }
            }
        }
    }
    if !ui.status.is_empty() {
        fit(dc,x,y+area.h-27,area.w-56,14,TEAL,&ui.status);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(ui: &mut Ui, game: &mut Game, slot: &Slot, choice: Choice) {
        let button = buttons(ui, 1084, 681, game).into_iter()
            .find(|button| button.choice == choice && button.enabled).unwrap();
        ui.mouse = Point { x: button.bounds.x + 5, y: button.bounds.y + 5 };
        let observed = ui.hovered(1084, 681, game).unwrap();
        assert!(observed == choice && ui.apply(observed, game, slot));
    }

    #[test]
    fn menu_targets_follow_scaled_pointer(){
        let game=Game::with_seed(11);
        let mut ui=Ui::playing();ui.open(Page::Title,&game);
        for (w,h) in [(640,400),(800,600),(1084,681),(1920,1080),(3840,2160)]{
            let (cw,ch)=crate::render::canvas(w,h);
            for b in buttons(&ui,cw,ch,&game){
                let a=b.bounds;
                assert!(a.x>=0 && a.y>=0 && a.x+a.w<=cw && a.y+a.h<=ch);
                ui.mouse=Point{x:(a.x+a.w/2)*w/cw,y:(a.y+a.h/2)*h/ch};
                crate::render::pointer(w,h,&mut ui.mouse);
                assert!(ui.hovered(cw,ch,&game)==Some(b.choice));
            }
        }
        let mut g=Game::new();
        click(&mut ui,&mut g,&Slot::isolated(),Choice::Join);
        assert!(ui.direct.is_some());
    }

    #[test]
    fn controls_cancel_confirm_and_reset(){
        let mut ui=Ui::playing();let mut game=Game::new();let slot=Slot::isolated();
        ui.open(Page::Pause,&game);
        click(&mut ui,&mut game,&slot,Choice::Settings);
        click(&mut ui,&mut game,&slot,Choice::Tab(3));
        click(&mut ui,&mut game,&slot,Choice::Bind(2));
        ui.bind_input(81,&slot);
        assert!(ui.swap==Some(81));
        ui.bind_input(27,&slot);
        assert_eq!(ui.settings.keys,DEFAULT_KEYS);
        click(&mut ui,&mut game,&slot,Choice::Bind(2));
        ui.bind_input(81,&slot);
        ui.bind_input(13,&slot);
        assert_eq!((ui.settings.keys[2],ui.settings.keys[27]),(81,69));
        assert_eq!(Settings::load(&slot),ui.settings);
        click(&mut ui,&mut game,&slot,Choice::Reset);
        assert_eq!(Settings::load(&slot).keys,DEFAULT_KEYS);
        click(&mut ui,&mut game,&slot,Choice::Close);
        assert!(ui.page==Page::Pause);
        std::fs::remove_file(slot.settings_path().unwrap()).unwrap();
    }
    #[test]
    fn graphics_pages_persist_and_reset_together(){
        let slot=Slot::isolated();
        let mut game=Game::new();
        let mut ui=Ui::new(&slot);
        for choice in [Choice::Settings,Choice::Preset(2),Choice::Adjust(Setting::Distance,1),Choice::Video(1),
            Choice::Adjust(Setting::Lightning,-1),Choice::Video(2),
            Choice::Adjust(Setting::Grain,-1),Choice::Adjust(Setting::Brightness,1)]{
            click(&mut ui,&mut game,&slot,choice);
        }
        let loaded=Ui::new(&slot).settings;
        assert_eq!(loaded,ui.settings);
        assert_eq!(loaded.draw_distance(),400.);
        assert_eq!(loaded.video.brightness,11);
        assert!(!loaded.video.lightning && !loaded.video.grain);
        click(&mut ui,&mut game,&slot,Choice::Reset);
        assert_eq!(Settings::load(&slot),Settings::default());
        std::fs::remove_file(slot.settings_path().unwrap()).unwrap();
    }
    #[test]
    fn settings_can_be_changed_from_the_title_without_starting_a_journey() {
        let slot = Slot::isolated();
        let mut game = Game::new();
        let mut ui = Ui::new(&slot);
        click(&mut ui, &mut game, &slot, Choice::Settings);
        click(&mut ui, &mut game, &slot, Choice::Adjust(Setting::Distance, -1));
        click(&mut ui,&mut game,&slot,Choice::Tab(1));
        click(&mut ui, &mut game, &slot, Choice::Adjust(Setting::Music, -1));
        click(&mut ui,&mut game,&slot,Choice::Tab(0));
        click(&mut ui, &mut game, &slot, Choice::Adjust(Setting::Shadows, -1));
        assert_eq!(ui.settings.draw_distance(), 175.0);
        assert_eq!(ui.settings.music, 1);
        assert!(!ui.settings.shadows);
        assert_eq!(Settings::load(&slot), ui.settings);
        assert!(!ui.has_active_journey());
        click(&mut ui, &mut game, &slot, Choice::Close);
        assert!(ui.page == Page::Title);
        std::fs::remove_file(slot.settings_path().unwrap()).unwrap();
    }

    #[test]
    fn recipe_cards_select_a_wagon_and_furniture_without_accidental_purchase() {
        let slot = Slot::isolated();
        let mut game = Game::new();
        game.interact();
        game.x = -0.37;
        game.z = -2.05;
        game.y = crate::game::DECK;
        game.wood = 24;
        game.metal = 27;
        let mut ui = Ui::playing();
        ui.open(Page::Craft, &game);
        click(&mut ui, &mut game, &slot, Choice::Wagon(Wagon::Shelter));
        assert!(game.wagons.is_empty());
        click(&mut ui, &mut game, &slot, Choice::Build);
        click(&mut ui, &mut game, &slot, Choice::Wagon(Wagon::Cargo));
        click(&mut ui, &mut game, &slot, Choice::Build);
        assert_eq!(game.wagons, [Wagon::Shelter, Wagon::Cargo]);
        click(&mut ui, &mut game, &slot, Choice::FurnitureTab);
        click(&mut ui, &mut game, &slot, Choice::Furniture(Furniture::Cupboard));
        click(&mut ui, &mut game, &slot, Choice::Build);
        assert_eq!(game.furniture_stock, (0, 1));
        assert_eq!((game.wood, game.metal), (2, 10));
        assert!(buttons(&ui, 1084, 681, &game).into_iter()
            .any(|button| button.choice == Choice::Build && !button.enabled));
    }

    #[test]
    fn five_independent_journeys_and_copy(){
        let base=Slot::isolated();
        let mut game=Game::with_seed(11);
        game.train=100.;
        base.write(&game).unwrap();
        let mut ui=Ui::new(&base);
        assert_eq!(ui.selected,0);
        click(&mut ui,&mut game,&base,Choice::Continue);
        assert_eq!(game.distance(),100);
        for i in 1..5{
            ui.escape(&game);
            click(&mut ui,&mut game,&base,Choice::SaveAs);
            click(&mut ui,&mut game,&base,Choice::Destination(i));
            assert_eq!(ui.selected,i);
            assert!(ui.page==Page::Pause);
            click(&mut ui,&mut game,&base,Choice::Close);
            game.train+=100.;
            assert!(ui.save(&game,&base,false));
        }
        ui.escape(&game);
        click(&mut ui,&mut game,&base,Choice::SaveAs);
        click(&mut ui,&mut game,&base,Choice::Destination(0));
        assert!(ui.page==Page::ConfirmCopy(0));
        click(&mut ui,&mut game,&base,Choice::Close);
        assert_eq!(ui.selected,4);
        for i in 0..5{
            let mut menu=Ui::new(&base);
            click(&mut menu,&mut game,&base,Choice::Select(i));
            click(&mut menu,&mut game,&base,Choice::Continue);
            assert_eq!(game.distance(),100*(i as u64+1));
        }
        click(&mut ui,&mut game,&base,Choice::Destination(1));
        click(&mut ui,&mut game,&base,Choice::ConfirmCopy(1));
        assert_eq!(base.numbered(1).read().unwrap().unwrap().distance(),500);
        click(&mut ui,&mut game,&base,Choice::ToTitle);
        click(&mut ui,&mut game,&base,Choice::Select(2));
        click(&mut ui,&mut game,&base,Choice::New);
        assert!(ui.page==Page::ConfirmNew);
        ui.escape(&game);
        click(&mut ui,&mut game,&base,Choice::Delete);
        click(&mut ui,&mut game,&base,Choice::ConfirmDelete);
        for i in 0..5{
            let s=base.numbered(i);
            assert_eq!(s.read().unwrap().is_none(),i==2);
            s.delete().unwrap();
        }
    }

    #[test]
    fn new_continue_and_delete_work_through_menu_buttons() {
        let slot = Slot::isolated();
        let mut game = Game::new();
        let mut ui = Ui::new(&slot);
        assert!(ui.default_title_choice() == Some(Choice::New));
        click(&mut ui, &mut game, &slot, Choice::New);
        assert!(ui.page == Page::Intro);
        assert!(ui.apply(Choice::StartJourney, &mut game, &slot));
        assert!(ui.page == Page::Playing);
        game.train = 70.0;
        ui.escape(&game);
        click(&mut ui, &mut game, &slot, Choice::ToTitle);
        game = Game::new();
        let mut ui = Ui::new(&slot);
        click(&mut ui, &mut game, &slot, Choice::Continue);
        assert_eq!(game.distance(), 70);
        assert!(ui.page == Page::Playing);

        ui.escape(&game);
        click(&mut ui, &mut game, &slot, Choice::ToTitle);
        click(&mut ui, &mut game, &slot, Choice::Delete);
        assert!(slot.read().unwrap().is_some());
        click(&mut ui, &mut game, &slot, Choice::Close);
        assert!(slot.read().unwrap().is_some());
        click(&mut ui, &mut game, &slot, Choice::Delete);
        click(&mut ui, &mut game, &slot, Choice::ConfirmDelete);
        assert!(slot.read().unwrap().is_none());
        assert!(ui.default_title_choice() == Some(Choice::New));
    }
}
