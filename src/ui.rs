use crate::{
    Handle, Point,
    game::{Game, save::{Slot, Summary}},
    render::{Color, label, label_width, rect},
    route::{Furniture, Wagon},
    settings::Settings,
};

const PAPER: Color = [244, 229, 198];
const MUTE: Color = [166, 178, 175];
const PANEL: Color = [23, 33, 37];
pub const INTRO_LENGTH: f32 = 9.0;
const WELL: Color = [31, 45, 50];
const LINE: Color = [61, 76, 80];
const GOLD: Color = [244, 183, 91];
const TEAL: Color = [113, 188, 174];
const RED: Color = [222, 129, 112];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Title,
    Intro,
    ConfirmNew,
    ConfirmDelete,
    Playing,
    Pause,
    Settings,
    Craft,
    Furnish(u32),
    Cargo,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Continue, New, Delete, Quit, ConfirmNew, ConfirmDelete, Close, Save, ToTitle, StartJourney,
    WagonsTab, FurnitureTab, Wagon(Wagon), Furniture(Furniture), Build, Place(Furniture), Edit(Furniture),
    Store, Take, Settings, Adjust(Setting, i8),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Setting { Distance, Effects, Shadows, Music, Sound }

impl Setting {
    const ALL: [Self; 5] = [Self::Distance, Self::Effects, Self::Shadows, Self::Music, Self::Sound];

    fn label(self) -> &'static str {
        match self { Self::Distance => "Дальность прорисовки", Self::Effects => "Детализация шейдеров",
            Self::Shadows => "Динамические тени", Self::Music => "Музыка", Self::Sound => "Звуки игры" }
    }

    fn change(self, value: &mut Settings, step: i8) {
        match self {
            Self::Distance => value.distance = value.distance.saturating_add_signed(step).min(2),
            Self::Effects => value.effects = step > 0,
            Self::Shadows => value.shadows = step > 0,
            Self::Music => value.music = value.music.saturating_add_signed(step).min(5),
            Self::Sound => value.sound = value.sound.saturating_add_signed(step).min(5),
        }
    }

    fn value(self, settings: Settings) -> String {
        match self {
            Self::Distance => format!("{:.0} м", settings.draw_distance()),
            Self::Effects => if settings.effects { "Высокая" } else { "Базовая" }.into(),
            Self::Shadows => if settings.shadows { "Вкл." } else { "Выкл." }.into(),
            Self::Music => format!("{}%", settings.music * 20),
            Self::Sound => format!("{}%", settings.sound * 20),
        }
    }
}

#[derive(Clone, Copy)]
enum SaveState { Empty, Ready(Summary), Damaged }

pub struct Ui {
    pub page: Page,
    pub intro_elapsed: f32,
    pub village_scene: Option<f32>,
    pub recording_time: f32,
    pub settings: Settings,
    settings_return: Page,
    state: SaveState,
    pub status: String,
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
        ui
    }

    pub fn playing() -> Self {
        Self {
            page: Page::Playing, intro_elapsed: 0.0, state: SaveState::Empty, status: String::new(),
            village_scene: None, recording_time: 0.0,
            settings: Settings::default(), settings_return: Page::Title,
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
        self.state = match slot.read() {
            Ok(Some(game)) => SaveState::Ready(Summary::from(&game)),
            Ok(None) => SaveState::Empty,
            Err(_) => SaveState::Damaged,
        };
    }

    pub fn save(&mut self, game: &Game, slot: &Slot, manual: bool) -> bool {
        match slot.write(game) {
            Ok(()) => {
                self.state = SaveState::Ready(Summary::from(game));
                if manual { self.status = "Рейс сохранён.".into(); }
                true
            }
            Err(_) => {
                self.status = "Не удалось записать сохранение.".into();
                false
            }
        }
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
            Choice::Continue => match slot.read() {
                Ok(Some(saved)) => { *game = saved; self.open(Page::Playing, game); }
                _ => { self.refresh(slot); self.status = "Не удалось загрузить сохранение.".into(); }
            },
            Choice::New if !matches!(self.state, SaveState::Empty) => self.open(Page::ConfirmNew, game),
            Choice::New | Choice::ConfirmNew => self.start_new(game, slot),
            Choice::Delete => self.open(Page::ConfirmDelete, game),
            Choice::ConfirmDelete => {
                if slot.delete().is_ok() {
                    self.state = SaveState::Empty;
                    self.page = Page::Title;
                    self.status = "Сохранение удалено.".into();
                } else {
                    self.status = "Не удалось удалить сохранение.".into();
                }
            }
            Choice::Quit => return false,
            Choice::StartJourney => self.open(Page::Playing, game),
            Choice::Settings => {
                self.settings_return = self.page;
                self.open(Page::Settings, game);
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
        match self.state {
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

    fn fill(self, dc: Handle, color: Color) { rect(dc, self.x, self.y, self.w, self.h, color); }
}

struct Button {
    bounds: BoxRect,
    choice: Choice,
    label: &'static str,
    enabled: bool,
    emphasized: bool,
}

fn panel(page: Page, w: i32, h: i32) -> BoxRect {
    let (width, height) = if page == Page::Craft { (740, 466) }
        else if page == Page::Title { (358, 448) }
        else if matches!(page, Page::Furnish(_) | Page::Settings | Page::Pause) { (495, 435) }
        else { (495, 390) };
    let width = width.min(w - 40).max(1);
    let x = if page == Page::Title { (w / 13).clamp(20, 98) } else { (w - width) / 2 };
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
            if matches!(ui.state, SaveState::Ready(_)) {
                row(Choice::Continue, "Продолжить рейс", true, true, 226);
            }
            row(Choice::New, "Новый рейс", true, !matches!(ui.state, SaveState::Ready(_)),
                if matches!(ui.state, SaveState::Ready(_)) { 277 } else { 226 });
            row(Choice::Settings, "Настройки", true, false, 326);
            button(Choice::Delete, "Удалить рейс", !matches!(ui.state, SaveState::Empty), false, 28, 378, width * 3 / 5 - 4, 34);
            button(Choice::Quit, "Выход", true, false, 28 + width * 3 / 5 + 4, 378, width * 2 / 5 - 4, 34);
        }
        Page::Pause => {
            row(Choice::Close, "Продолжить рейс", true, true, 144);
            row(Choice::Save, "Сохранить рейс", true, false, 196);
            row(Choice::ToTitle, "Сохранить и выйти в меню", true, false, 248);
            row(Choice::Settings, "Настройки", true, false, 300);
            row(Choice::Quit, "Выйти из игры", true, false, 352);
        }
        Page::Settings => {
            for (index, setting) in Setting::ALL.into_iter().enumerate() {
                let mut lower = ui.settings;
                let mut higher = ui.settings;
                setting.change(&mut lower, -1);
                setting.change(&mut higher, 1);
                let y = 110 + index as i32 * 48;
                button(Choice::Adjust(setting, -1), "−", lower != ui.settings, false, frame.w - 118, y, 37, 32);
                button(Choice::Adjust(setting, 1), "+", higher != ui.settings, false, frame.w - 68, y, 37, 32);
            }
            button(Choice::Close, "Назад", true, true, 28, 361, width, 43);
        }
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
    let width = label_width(dc, size, text);
    label(dc, area.x + (area.w - width) / 2, area.y + y, size, color, text);
}

fn draw_card(dc: Handle, ui: &Ui, game: &Game, button: &Button, (wood, metal): (u32, u32), description: &str, chosen: bool) {
    let area = button.bounds;
    area.fill(dc, if chosen || area.contains(ui.mouse) { [51, 66, 66] } else { WELL });
    rect(dc, area.x, area.y, area.w, 2, if chosen { GOLD } else { LINE });
    center_label(dc, area, 10, 17, PAPER, button.label);
    center_label(dc, area, 36, if area.w<185 {11} else {13}, MUTE, description);
    let affordable = game.wood >= wood && game.metal >= metal;
    center_label(dc, area, 63, 14, if affordable { TEAL } else { RED }, &format!("Доски {wood}  ·  Металл {metal}"));
}

pub fn draw(dc: Handle, w: i32, h: i32, game: &Game, ui: &Ui) {
    if ui.page == Page::Intro {
        let bar = (h / 7).clamp(54, 91);
        rect(dc, 0, 0, w, bar / 2, [17, 18, 19]);
        rect(dc, 0, h - bar, w, bar, [17, 18, 19]);
        let line = if ui.intro_elapsed < 3.17 { "Раньше в эфире с утра до ночи ругались." }
            else if ui.intro_elapsed < 5.18 { "Три дня тишины." }
            else if ui.intro_elapsed < crate::audio::INTRO_SECONDS { "Хоть бы кто выругался." }
            else { "W — тяга   ·   S — тормоз   ·   E — выйти из кабины" };
        center_label(dc, BoxRect { x: 8, y: h - bar, w: w - 16, h: bar }, 8, if w >= 700 { 20 } else { 14 }, PAPER, line);
        center_label(dc, BoxRect { x: 0, y: h - bar, w, h: bar }, 33, 13, MUTE, "Enter или Esc — начать рейс");
        rect(dc, 0, h - 3, (w as f32 * (ui.intro_elapsed / INTRO_LENGTH).clamp(0.0, 1.0)) as i32, 3, GOLD);
        return;
    }
    let area = panel(ui.page, w, h);
    let (x, y) = (area.x + 28, area.y);
    rect(dc, area.x + 8, y + 9, area.w, area.h, [14, 23, 26]);
    area.fill(dc, PANEL);
    rect(dc, area.x, y, 4, area.h, GOLD);
    rect(dc, x, y + 28, 44, 3, GOLD);
    let title = match ui.page {
        Page::Title => "ПЫЛЬНЫЙ",
        Page::Pause => "Пауза",
        Page::Settings => "Настройки",
        Page::ConfirmNew => "Начать новый рейс?",
        Page::ConfirmDelete => "Удалить сохранение?",
        Page::Craft => "Верстак",
        Page::Furnish(_) => "Обстановка вагона",
        Page::Cargo => "Складской вагон",
        Page::Playing | Page::Intro => return,
    };
    label(dc, x, y + 43, if ui.page == Page::Title { 42 } else { 29 }, PAPER, title);
    match ui.page {
        Page::Title => {
            label(dc, x, y + 87, 42, GOLD, "ПЕРЕГОН");
            label(dc, x, y + 140, 16, MUTE, "Выживание на поезде в пустыне");
            rect(dc, x, y + 173, area.w - 56, 35, WELL);
            match ui.state {
                SaveState::Ready(summary) => {
                    label(dc, x+12, y+180, 15, PAPER, &format!("День {}  ·  {:.2} км  ·  Вагонов {}", summary.day,
                        summary.distance as f64 / 1000.0, summary.wagons));
                }
                SaveState::Empty => { label(dc, x+12, y+180, 15, MUTE, "Сохранений пока нет"); }
                SaveState::Damaged => { label(dc, x+12, y+180, 15, RED, "Сохранение не читается"); }
            }
        }
        Page::ConfirmNew | Page::ConfirmDelete => {
            label(dc, x, y+102, 16, MUTE, if ui.page == Page::ConfirmNew {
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
            rect(dc, x, y + 93, area.w - 56, 35, WELL);
            label(dc, x + 12, y + 101, 15, TEAL, &format!("День {}  ·  {:.2} км  ·  {:.1} л топлива",
                game.day, game.distance() as f64 / 1000.0, game.fuel));
        }
        Page::Settings => {
            for (index, setting) in Setting::ALL.into_iter().enumerate() {
                let row = y + 110 + index as i32 * 48;
                rect(dc, x, row + 36, area.w - 56, 1, LINE);
                label(dc, x, row + 5, 15, PAPER, setting.label());
                let value = setting.value(ui.settings);
                label(dc, area.x + area.w - 132 - label_width(dc, 15, &value), row + 5, 15, TEAL, &value);
            }
        }
        Page::Playing | Page::Intro => {}
    }
    for button in buttons(ui, w, h, game) {
        let bounds = button.bounds;
        match button.choice {
            Choice::Wagon(wagon) => draw_card(dc, ui, game, &button, wagon.recipe(), wagon.description(), ui.wagon == wagon),
            Choice::Furniture(furniture) => draw_card(dc, ui, game, &button, furniture.recipe(),
                &format!("В рюкзаке: {}", game.furniture_count(furniture)), ui.furniture == furniture),
            _ => {
                let hovered = button.enabled && bounds.contains(ui.mouse);
                let color = if !button.enabled { [29, 42, 46] }
                    else if button.emphasized && hovered { [255, 207, 123] }
                    else if button.emphasized { GOLD } else if hovered { [50, 67, 68] } else { WELL };
                bounds.fill(dc, color);
                let ink = if !button.enabled { [114,133,132] } else if button.emphasized { PANEL } else { PAPER };
                center_label(dc, bounds, if bounds.h < 38 { 7 } else { 10 }, 16, ink, button.label);
            }
        }
    }
    if !ui.status.is_empty() {
        label(dc, x, y + area.h - 25, 14, TEAL, &ui.status);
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
    fn settings_can_be_changed_from_the_title_without_starting_a_journey() {
        let slot = Slot::isolated();
        let mut game = Game::new();
        let mut ui = Ui::new(&slot);
        click(&mut ui, &mut game, &slot, Choice::Settings);
        click(&mut ui, &mut game, &slot, Choice::Adjust(Setting::Distance, -1));
        click(&mut ui, &mut game, &slot, Choice::Adjust(Setting::Music, -1));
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
