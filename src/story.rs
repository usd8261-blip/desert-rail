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
pub const DESKS: [(f32,f32);4]=[(7.35,6.45),(8.64,6.55),(9.96,6.34),(10.1,3.44)];
pub const JACKET_LINE:&str="Чуть сердце не встало… У Мишки на локте заплатка. А тут нет.";
pub const JACKET:(f32,f32)=(-6.,0.);
pub const PRAM:(f32,f32)=(-2.,3.6);
pub const BAGS:(f32,f32)=(2.6,-2.);
pub const CAR:(f32,f32)=(-5.8,5.25);
pub const BOARD:&str="Воду брать у дежурного. Детей без взрослых не выпускать.";
pub const CLUES:[((f32,f32),&str,&str);7]=[
    (JACKET,"Детская куртка",JACKET_LINE),
    (PRAM,"Коляска","Коляска пустая. В колесе застрял край одеяла."),
    (BAGS,"Раскрытые сумки","Документы, ключи, мелочь… Даже сумки застегнуть не успели."),
    (CAR,"Брошенная машина","Ключ в замке. Дверь так и осталась открытой."),
    ((15.65,5.),"Прочитать доску",BOARD),
    ((12.65,6.6),"Ночлег в классе","Вместо подушки свернули свитер. А рядом ещё одна постель, детская."),
    ((9.97,3.45),"Лекарства","Все упаковки пустые. В бутылке на дне ещё осталось немного воды."),
];

pub fn outside_wall(x:f32,z:f32)->bool{
    let (a,b)=(x-CAR.0,z-CAR.1);
    (a.abs()<1.08 && b.abs()<2.25) || ((-2.18.. -0.85).contains(&a) && (b+0.98).abs()<0.18)
        || ((x-PRAM.0).abs()<0.62 && (z-PRAM.1).abs()<0.72)
}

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
        || DESKS.iter().any(|&(a,b)| (x-a+0.14).abs()<0.72 && (z-b).abs()<0.88)
}
