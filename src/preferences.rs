use crate::settings::{GROUPS,DEFAULT_KEYS,action,name};

#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Setting{Mirrors,Reflections,Rays,Puddles,Particles,Drops,Lightning,Mist,Vignette,Grain,Brightness,Contrast,Saturation,Distance,Effects,Shadows,Motion,Music,Sound,Master,Dialogue,Chat,Mic,Sensitivity,Invert,Fov,Tips,Aim}

impl Setting{
    fn list(tab:usize,page:usize)->&'static [(Self,&'static str)]{
        use Setting::*;
        match tab{
            0 if page==1=>&[(Reflections,"Отражения объектов в озёрах"),(Puddles,"Лужи после дождя"),(Particles,"Дождь и снег"),(Drops,"Капли на стёклах"),(Lightning,"Вспышки молний"),(Mist,"Утренний туман")],
            0 if page==2=>&[(Brightness,"Яркость"),(Contrast,"Контрастность"),(Saturation,"Насыщенность"),(Vignette,"Затемнение по краям"),(Grain,"Зернистость"),(Motion,"Движение камеры в главном меню")],
            0=>&[(Distance,"Дальность прорисовки"),(Effects,"Детализация шейдеров"),(Shadows,"Динамические тени"),(Mirrors,"Зеркала в кабине"),(Rays,"Лучи света в окнах")],
            1=>&[(Master,"Общая громкость"),(Music,"Музыка"),(Sound,"Звуки игры"),(Dialogue,"Озвучка персонажей"),(Chat,"Голоса других игроков"),(Mic,"Микрофон при удержании кнопки")],
            _=>&[(Sensitivity,"Чувствительность мыши"),(Invert,"Инверсия по вертикали"),(Fov,"Вертикальный угол обзора"),(Tips,"Панель горячих клавиш"),(Aim,"Прицел")]
        }
    }
    fn change(self,v:&mut Settings,step:i8){
        use Setting::*;
        let adjust=|a:&mut u8,min,max,rate|*a=a.saturating_add_signed(step*rate).clamp(min,max);
        match self{
            Mirrors=>v.video.mirrors=step>0,
            Reflections=>v.video.reflections=step>0,
            Rays=>v.video.rays=step>0,
            Puddles=>v.video.puddles=step>0,
            Particles=>v.video.particles=step>0,
            Drops=>v.video.drops=step>0,
            Lightning=>v.video.lightning=step>0,
            Mist=>v.video.mist=step>0,
            Vignette=>v.video.vignette=step>0,
            Grain=>v.video.grain=step>0,
            Brightness=>adjust(&mut v.video.brightness,5,15,1),
            Contrast=>adjust(&mut v.video.contrast,5,15,1),
            Saturation=>adjust(&mut v.video.saturation,5,15,1),
            Distance=>adjust(&mut v.distance,0,3,1),Effects=>v.effects=step>0,Shadows=>v.shadows=step>0,
            Music=>adjust(&mut v.music,0,5,1),Sound=>adjust(&mut v.sound,0,5,1),
            Master=>adjust(&mut v.master,0,5,1),Dialogue=>adjust(&mut v.dialogue,0,5,1),
            Chat=>adjust(&mut v.chat,0,5,1),Mic=>v.mic=step>0,Motion=>v.title_motion=step>0,
            Sensitivity=>adjust(&mut v.sensitivity,1,30,1),Invert=>v.invert=step>0,
            Fov=>adjust(&mut v.fov,50,100,2),Tips=>v.tips=step>0,Aim=>v.aim=step>0,
        }
    }
    fn value(self,s:Settings)->String{
        use Setting::*;
        let toggle=|on|if on{"Вкл.".to_owned()}else{"Выкл.".to_owned()};
        let volume=|n:u8|format!("{} %",n*20);
        match self{
            Mirrors=>toggle(s.video.mirrors),
            Reflections=>toggle(s.video.reflections),
            Rays=>toggle(s.video.rays),
            Puddles=>toggle(s.video.puddles),
            Particles=>toggle(s.video.particles),
            Drops=>toggle(s.video.drops),
            Lightning=>toggle(s.video.lightning),
            Mist=>toggle(s.video.mist),
            Vignette=>toggle(s.video.vignette),
            Grain=>toggle(s.video.grain),
            Brightness=>format!("{} %",s.video.brightness*10),
            Contrast=>format!("{} %",s.video.contrast*10),
            Saturation=>format!("{} %",s.video.saturation*10),
            Distance=>format!("{:.0} м",s.draw_distance()),Effects=>if s.effects{"Высокая"}else{"Базовая"}.into(),
            Shadows=>toggle(s.shadows),Music=>volume(s.music),Sound=>volume(s.sound),Master=>volume(s.master),
            Dialogue=>volume(s.dialogue),Chat=>volume(s.chat),Mic=>toggle(s.mic),Motion=>toggle(s.title_motion),
            Sensitivity=>format!("{} %",s.sensitivity as u16*10),Invert=>toggle(s.invert),
            Fov=>format!("{}°",s.fov),Tips=>toggle(s.tips),Aim=>toggle(s.aim)
        }
    }
}
impl Ui{
    fn persist(&mut self,slot:&Slot,msg:&str){
        self.status=if self.settings.store(slot).is_ok(){msg.into()}else{"Не удалось записать настройки.".into()};
    }
    pub fn bind_input(&mut self,key:u8,slot:&Slot){
        let Some(i)=self.binding else{return;};
        if key==27{self.binding=None;self.swap=None;self.status.clear();return;}
        let key=if key==13 && self.swap.is_some(){self.swap.take().unwrap()}else{
            self.swap=None;
            match self.settings.conflict(i,key){
                Err(msg)=>{self.status=msg.into();return;}
                Ok(Some(other))=>{
                    self.swap=Some(key);
                    self.status=format!("{} уже назначена на «{}». Enter — поменять местами, Esc — отменить.",name(key),action(other));
                    return;
                }
                Ok(None)=>key
            }
        };
        if self.settings.assign(i,key).is_ok(){
            self.binding=None;
            self.persist(slot,&format!("{}   ·   {}",action(i),name(key)));
        }
    }
}
fn setting_row(ui:&Ui,n:usize)->i32{
    if ui.tab!=0 {136+n as i32*44}
    else {171+38*(n as i32+(ui.video_page==0) as i32)}
}
fn preferences_buttons(ui:&Ui,button:&mut impl FnMut(Choice,&'static str,bool,bool,i32,i32,i32,i32)){
    for (i,text) in ["Графика","Звук","Обзор и HUD","Клавиши"].into_iter().enumerate(){
        button(Choice::Tab(i),text,true,ui.tab==i,28+173*i as i32,83,165,36);
    }
    if ui.tab==3{
        for (i,(text,_)) in GROUPS.iter().enumerate(){
            button(Choice::Group(i),text,true,ui.group==i,28+173*i as i32,130,165,32);
        }
        for (n,&(id,_)) in GROUPS[ui.group].1.iter().enumerate(){
            button(Choice::Bind(id),"",true,false,28+(n/6) as i32*346,174+n as i32%6*37,338,33);
        }
    }else{
        if ui.tab==0{
            for (i,text) in ["Основные","Эффекты","Изображение"].into_iter().enumerate(){
                button(Choice::Video(i),text,true,ui.video_page==i,28+230*i as i32,130,224,32);
            }
            if ui.video_page==0{
                for (i,text) in ["Низкий","Средний","Высокий"].into_iter().enumerate(){
                    button(Choice::Preset(i),text,true,ui.settings.matches_preset(i),226+164*i as i32,171,158,32);
                }
            }
        }
        for (n,&(setting,_)) in Setting::list(ui.tab,ui.video_page).iter().enumerate(){
            for step in [-1,1]{
                let mut s=ui.settings;
                setting.change(&mut s,step);
                button(Choice::Adjust(setting,step),if step<0{"−"}else{"+"},s!=ui.settings,false,
                    if step<0{519}else{666},setting_row(ui,n),46,34);
            }
        }
    }
    button(Choice::Close,"Назад",true,true,28,412,150,40);
    button(Choice::Reset,if ui.tab==3{"Сбросить клавиши"}else{"Сбросить вкладку"},true,false,506,412,206,40);
}
fn preference_values(dc:Handle,ui:&Ui,x:i32,y:i32){
    if ui.tab!=3{
        if ui.tab==0 && ui.video_page==0{
            let custom=!(0..3).any(|i|ui.settings.matches_preset(i));
            label(dc,x,y+177,16,PAPER,if custom{"Свой профиль"}else{"Профиль качества"});
        }
        for (n,&(setting,title)) in Setting::list(ui.tab,ui.video_page).iter().enumerate(){
            let row=y+setting_row(ui,n);
            label(dc,x,row+6,16,PAPER,title);
            let value=setting.value(ui.settings);
            label(dc,x+587-label_width(dc,16,&value)/2,row+6,16,TEAL,&value);
            rect(dc,x,row+36,684,1,LINE);
        }
    }
    if ui.status.is_empty(){
        let text=match ui.tab{
            0=>"Изменения применяются сразу и сохраняются автоматически.",
            1=>"Отключение микрофона не мешает слышать других игроков.",
            2=>"Чувствительность и угол обзора действуют во время рейса.",
            _=>"Выбери действие, затем нажми клавишу или кнопку мыши. Esc — отмена."
        };
        label(dc,x,y+472,14,MUTE,text);
    }
}
fn binding_row(dc:Handle,ui:&Ui,b:BoxRect,i:usize){
    let active=ui.binding==Some(i);
    let col=if active{GOLD}else if b.contains(ui.mouse){[49,68,85]}else{WELL};
    b.fill(dc,col);
    fit(dc,b.x+11,b.y+6,226,15,if active{PANEL}else{PAPER},action(i));
    let key=if active{"…".into()}else{ui.settings.binding(i)};
    tile(dc,b.x+b.w-87,b.y+4,81,25,7,PANEL);
    label(dc,b.x+b.w-47-label_width(dc,14,&key)/2,b.y+7,14,if ui.settings.keys[i]==DEFAULT_KEYS[i]{MUTE}else{TEAL},&key);
}