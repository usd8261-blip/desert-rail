fn square_evidence(s:&mut Scene){
    use crate::story::{JACKET,PRAM,BAGS,CAR};
    let iron=[64,68,65];let dark=[37,36,35];let cream=[217,196,150];
    let (x,z)=JACKET;
    let red=[183,43,32];
    // Hood and lining, padded body, two outstretched sleeves and knitted cuffs.
    s.block([x,0.025,z],[0.73,0.094,0.56],red);
    s.block([x+0.43,0.028,z],[0.29,0.12,0.39],red);
    s.block([x+0.415,0.15,z],[0.2,0.016,0.28],cream);
    for f in [-1.,1.]{
        for j in 0..6{
            let u=j as f32;
            s.block([x+0.238-u*0.06,0.024,z+f*(0.283+u*0.061)],[0.19,0.088-u*0.004,0.12],if j==3{GOLD}else if j==5{dark}else{red});
        }
        s.block([x-0.14,0.121,z+f*0.16],[0.17,0.021,0.15],[148,35,27]);
        s.block([x+0.16,0.122,z+f*0.145],[0.058,0.012,0.26],GOLD);
    }
    s.block([x,0.122,z],[0.72,0.014,0.019],cream);
    s.block([x-0.32,0.139,z],[0.072,0.01,0.04],iron);

    // Pram lying on its side, wheel axles now vertical.
    let (x,z)=PRAM;
    let blue=[62,98,118];
    s.block([x,0.025,z],[0.52,0.66,1.04],blue);
    s.block([x-0.265,0.08,z],[0.034,0.54,0.87],cream);
    s.block([x-0.32,0.03,z+0.41],[0.48,0.64,0.31],blue);
    s.block([x-0.52,0.03,z+0.23],[0.08,0.66,0.36],blue);
    for y in [0.08,0.69]{
        s.block([x+0.4,y,z],[0.073,0.048,1.03],iron);
        s.block([x+0.12,y,z+0.71],[0.064,0.048,0.49],iron);
        for dz in [-0.42,0.42]{
            s.cylinder([x+0.41,y,z+dz],0.21,0.079,1,dark);
            s.cylinder([x+0.41,y,z+dz],0.147,0.09,1,cream);
            s.cylinder([x+0.41,y,z+dz],0.05,0.102,1,iron);
        }
    }
    s.block([x+0.12,0.08,z+0.95],[0.08,0.64,0.08],dark);
    s.block([x-0.22,0.025,z-0.48],[0.5,0.13,0.57],cream);
    s.block([x+0.13,0.026,z-0.55],[0.55,0.035,0.24],cream);

    let (x,z)=BAGS;
    for (a,b,c) in [(x,z,[112,67,40]),(x+0.84,z-0.46,[77,79,52])]{
        s.block([a,0.02,b],[0.61,0.26,0.44],c);
        s.block([a,0.281,b],[0.52,0.012,0.35],dark);
        s.block([a+0.07,0.294,b],[0.29,0.032,0.26],cream);
        s.block([a,0.12,b+0.23],[0.6,0.5,0.052],c);
        s.block([a-0.06,0.022,b-0.39],[0.31,0.02,0.21],cream);
    }
    s.cylinder([x-0.42,0.039,z],0.052,0.015,1,GOLD);
    s.block([x-0.43,0.03,z-0.09],[0.03,0.015,0.13],iron);
    for j in 0..6{s.cylinder([x-0.5+0.18*(j as f32).sin(),0.029,z-0.38+j as f32*0.05],0.024,0.009,1,GOLD);}

    let (x,z)=CAR;
    let paint=[119,133,119];let glass=[47,63,69];
    s.block([x,0.33,z],[1.94,0.57,4.23],paint);
    s.block([x,0.92,z+0.16],[1.76,0.72,2.36],glass);
    s.block([x,1.64,z+0.16],[1.89,0.09,2.5],paint);
    for side in [-1.,1.]{
        for dz in [-1.4,1.4]{
            s.cylinder([x+side*0.96,0.39,z+dz],0.39,0.26,0,dark);
            s.cylinder([x+side*1.1,0.39,z+dz],0.223,0.032,0,iron);
        }
        for dz in [-1.02,0.15,1.34]{s.block([x+side*0.88,0.89,z+dz],[0.072,0.79,0.08],paint);}
        s.block([x+side*0.7,0.61,z-2.125],[0.41,0.2,0.04],cream);
        s.block([x+side*0.69,0.66,z+2.13],[0.47,0.16,0.052],[132,39,23]);
        s.block([x,0.38,z+side*2.15],[2.,0.17,0.12],iron);
    }
    s.block([x-0.96,0.4,z-0.43],[0.11,1.19,1.1],dark);
    s.block([x-1.47,0.39,z-0.98],[1.12,0.55,0.1],paint);
    s.block([x-1.47,0.94,z-0.98],[1.1,0.63,0.07],glass);
    s.block([x-1.81,0.81,z-1.046],[0.2,0.052,0.06],iron);
    s.block([x-1.47,1.56,z-0.98],[1.14,0.065,0.1],paint);
    s.block([x-1.99,0.9,z-0.98],[0.065,0.7,0.1],paint);
}

fn chalk_notice(s:&mut Scene){
    let glyph=|c|match c{
        'А'=>[6,9,15,9,9],'Б'=>[15,8,14,9,14],'В'=>[14,9,14,9,14],
        'Г'=>[15,8,8,8,8],'Д'=>[6,6,6,15,9],'Е'=>[15,8,14,8,15],
        'Ж'=>[21,21,14,21,21],'З'=>[14,1,6,1,14],'К'=>[9,10,12,10,9],
        'Й'=>[6,9,11,13,9],'Л'=>[7,5,5,5,9],'Н'=>[9,9,15,9,9],
        'О'=>[6,9,9,9,6],'П'=>[15,9,9,9,9],'Р'=>[14,9,14,8,8],
        'С'=>[7,8,8,8,7],'Т'=>[14,4,4,4,4],'У'=>[9,9,7,1,14],
        'Х'=>[9,9,6,9,9],'Ы'=>[17,17,29,21,29],'Ь'=>[8,8,14,9,14],
        _=>[0;5]
    };
    for (r,line) in ["ВОДУ БРАТЬ","У ДЕЖУРНОГО","ДЕТЕЙ БЕЗ ВЗРОСЛЫХ","НЕ ВЫПУСКАТЬ"].iter().enumerate(){
        let start=5.+line.chars().count() as f32*0.105;
        for (i,c) in line.chars().enumerate(){
            for (j,bits) in glyph(c).iter().enumerate(){
                for k in 0..5 {
                    if bits&(16>>k)!=0 {
                        let shift=if matches!(c,'Ж'|'Ы'){0.}else{0.035};
                        let z=start-i as f32*0.21-k as f32*0.035+shift;
                        let y=2.44-r as f32*0.337-j as f32*0.048;
                        s.face(&[[15.687,y,z],[15.687,y,z-0.036],[15.687,y-0.049,z-0.036],[15.687,y-0.049,z]],[230,223,187]);
                    }
                }
            }
        }
    }
}