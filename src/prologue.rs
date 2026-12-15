// Cue starts in seconds. Each paragraph is composed for a small game window.
pub const DRIVER_AT:f32=100.;
pub const LIDA_AT:f32=114.;
pub const INTRO_LENGTH:f32=136.;
const CUES:&[(f32,&str,&str)]=&[
    (0.,"ПРОЛОГ","До следующей пятницы"),
    (4.,"ВОСКРЕСЕНЬЕ   /   СЕВЕРНАЯ","Последний раз Коля видел сына за кухонным столом.\nМишка в одной футболке возился с игрушечным паровозом.\nКолесо отвалилось ещё неделю назад."),
    (13.,"ВОСКРЕСЕНЬЕ   /   СЕВЕРНАЯ","— Пап, а ты сегодня опять уезжаешь?\n— Ага. В пятницу вернусь.\n— Ты в прошлый раз тоже так говорил."),
    (20.,"ВОСКРЕСЕНЬЕ   /   СЕВЕРНАЯ","Лида усмехнулась у плиты.\n— Слышал? Уже и ребёнок тебе не верит.\nКоля отставил чашку и присел рядом с сыном."),
    (28.,"ВОСКРЕСЕНЬЕ   /   СЕВЕРНАЯ","— Давай так. Вернусь — вместе починим.\nИ в кабине тебя прокачу.\n— Правда?  — Честное слово."),
    (35.,"ВОСКРЕСЕНЬЕ   /   У ДВЕРИ","Лида сунула ему в карман фотографию. Они втроём у озера,\nпрошлым летом. Мишка зажмурился от солнца.\n— А то забудешь, как мы выглядим."),
    (44.,"ВОСКРЕСЕНЬЕ   /   У ДВЕРИ","Коля поцеловал жену в щёку и вышел.\nУже с лестницы услышал привычное\n«Коль! Дверь!»"),
    (51.,"ПОНЕДЕЛЬНИК   /   В РЕЙСЕ","На станции задержали грузовой состав.\nДиспетчер сказал, что на перегоне работают врачи.\nВо вторник перестали ходить пассажирские."),
    (59.,"СРЕДА   /   ПОСЛЕДНИЙ ЗВОНОК","Лида говорила тихо. За её спиной кто-то кричал.\n— Коль, ты когда домой?\n— В пятницу. А что случилось?"),
    (66.,"СРЕДА   /   ПОСЛЕДНИЙ ЗВОНОК","— Серёгу из третьего дома увезли. Он на жену бросился.\nГоворят, заболел чем-то. В школе уроки отменили.\n— Лид, закройтесь пока. Я попробую отпроситься."),
    (75.,"СРЕДА   /   ПОСЛЕДНИЙ ЗВОНОК","— Ты только осторожнее там, ладно?\nКоля обещал перезвонить вечером.\nК вечеру связь пропала."),
    (82.,"ЧЕТВЕРГ   /   НА ПУТЯХ","Посреди путей стоял Петрович. Коля узнал его по жилету.\nКарман зашит белыми нитками. Девять лет вместе отработали.\nКоля дал гудок. Потом ещё один. Ударил по тормозам."),
    (92.,"ЧЕТВЕРГ   /   НА ПУТЯХ","Петрович медленно повернулся.\nОдной половины лица у него почти не было.\nТак Коля впервые увидел заражённого."),
    (DRIVER_AT,"ПЯТНИЦА   /   КАБИНА","Раньше в эфире с утра до ночи ругались."),
    (DRIVER_AT+3.17,"ПЯТНИЦА   /   КАБИНА","Три дня тишины."),
    (DRIVER_AT+5.18,"ПЯТНИЦА   /   КАБИНА","Хоть бы кто выругался."),
    (108.,"ПЯТНИЦА   /   КАБИНА","Сегодня он должен был быть дома.\n— Северная, приём. Ответьте хоть кто-нибудь.\nКоля уже потянулся выключить рацию."),
    (LIDA_AT,"ПЯТНИЦА   /   ЛИДА",crate::story::SIGNAL),
    (119.,"ПЯТНИЦА   /   КАБИНА","— Лид, повтори! Где Мишка? Лида!\nОн ещё несколько минут держал кнопку передачи."),
    (125.,"ПЯТНИЦА   /   РАССВЕТ","Коля поправил фотографию под стеклом приборной панели\nи положил руку на рычаг. За окном уже светало."),
    (132.,"ПЫЛЬНЫЙ ПЕРЕГОН   /   ГЛАВА ПЕРВАЯ","Последний сигнал"),
];

pub fn next_cue(time:f32)->f32{
    CUES.iter().find(|c|c.0>time).map_or(INTRO_LENGTH,|c|c.0)
}

pub fn intro_voice(t:f32)->Option<(bool,f32)>{
    if (DRIVER_AT..DRIVER_AT+crate::audio::INTRO_SECONDS).contains(&t){Some((false,t-DRIVER_AT))}
    else if (LIDA_AT..LIDA_AT+crate::audio::SIGNAL_SECONDS).contains(&t){Some((true,t-LIDA_AT))}
    else {None}
}

fn draw_prologue(dc:Handle,w:i32,h:i32,t:f32){
    let idx=CUES.partition_point(|c|c.0<=t).saturating_sub(1);
    let (_,heading,text)=CUES[idx];
    let card=idx==0 || idx+1==CUES.len();
    let ink=PANEL;
    let top=(h/15).clamp(34,56);
    let bar=(h/4).clamp(118,178);
    rect(dc,0,0,w,top,ink);
    rect(dc,0,h-bar,w,bar,ink);
    let area=BoxRect{x:0,y:0,w,h};
    center_label(dc,area,(top-17)/2,15,TEAL,heading);
    let step_w=((w-80)/CUES.len() as i32).min(45);
    let origin=(w-step_w*CUES.len() as i32)/2;
    for i in 0..CUES.len(){tile(dc,origin+i as i32*step_w,h-bar+5,step_w-4,3,2,if i<=idx{GOLD}else{LINE});}
    let mut font=if card{(w/27).clamp(22,42)}else{(h/33).clamp(15,23)};
    while font>10 && text.lines().any(|l|label_width(dc,font,l)>w-30){font-=1;}
    let step=font+6;
    let y=h-bar+(bar-30-step*text.lines().count() as i32)/2;
    for (n,line) in text.lines().enumerate(){
        center_label(dc,area,y+n as i32*step,font,if card{GOLD}else{PAPER},line);
    }
    center_label(dc,area,h-27,13,MUTE,"Пробел — дальше     ·     Enter или Esc — начать рейс");
    rect(dc,0,h-3,(w as f32*(t/INTRO_LENGTH).clamp(0.,1.)) as i32,3,GOLD);
}
#[test]
fn prologue_timing(){
    assert!(CUES.windows(2).all(|p|p[0].0<p[1].0));
    assert_eq!(next_cue(132.),INTRO_LENGTH);
    assert_eq!(intro_voice(0.),None);
    assert_eq!(intro_voice(DRIVER_AT),Some((false,0.)));
    assert_eq!(intro_voice(LIDA_AT),Some((true,0.)));
    assert!(DRIVER_AT+crate::audio::INTRO_SECONDS<108.);
    assert!(LIDA_AT+crate::audio::SIGNAL_SECONDS<119.);
}