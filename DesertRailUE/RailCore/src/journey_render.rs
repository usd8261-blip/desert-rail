fn livery(id:u8,original:Color)->Color {
    [original,[135,43,35],[39,67,116],[48,91,55],[181,115,41]][id as usize]
}

fn cab_panel(scene:&mut Scene,game:&Game) {
    let brass=[182,136,68];
    scene.block([0.72,2.29,-0.97],[1.04,0.42,0.32],[48,50,45]);
    for (x,value) in [(0.45,game.speed/25.),(0.74,game.pressure/12.),(1.03,game.battery/100.)] {
        scene.cylinder([x,2.52,-1.15],0.136,0.08,2,brass);
        scene.emissive=game.lit();
        scene.cylinder([x,2.52,-1.197],0.116,0.018,2,[230,211,162]);
        scene.emissive=false;
        for i in 0..11 {
            let (s,c)=(i as f32*0.46-2.3).sin_cos();
            scene.block([x+s*0.098,2.514+c*0.098,-1.208],[0.012,0.012,0.007],[47,41,38]);
        }
        let (s,c)=(value*4.6-2.3).sin_cos();
        scene.face(&[[x-0.012,2.52,-1.216],[x+0.012,2.52,-1.216],[x+s*0.1,2.52+c*0.1,-1.216]],[166,37,22]);
    }
    for (x,f) in [(0.46,1.),(1.06,-1.)] {
        let tip=[x,2.45,-1.46+(f*game.throttle).max(0.)*0.21];
        let mut lever=Model::new(scene,[0.;3],0.,0.);
        lever.limb([x,2.3,-1.26],tip,[0.024;2],[0.024;2],brass);
        scene.cylinder(tip,0.044,0.139,0,if f>0. {[62,98,68]}else{[163,48,35]});
    }
    scene.block([0.76,2.18,-1.29],[0.87,0.14,0.46],[75,57,43]);
    if game.speed>0.1 || game.fuel>0. {
        let power=game.speed/24.;
        for i in 0..13 {
            let t=(game.motion_time*(0.39+power*0.45)+i as f32/13.).fract();
            let r=(0.12+power*0.18+t*0.61)*(1.-t).sqrt();
            let start=scene.vertices.len();
            scene.cylinder([0.32*t*(t*9.).sin(),4.02+t*(2.5+power*2.),2.94-t*t*(2.+power*8.)],r,r*1.52,1,[75,72,67]);
            for v in &mut scene.vertices[start..] {v.color[3]=5.+t*0.8;}
        }
        for s in [-1.,1.] {
            for i in 0..5 {
                let t=(game.motion_time*1.8+i as f32*0.2).fract();
                let r=0.16*power*(1.-t);
                if r<0.008 {continue;}
                let start=scene.vertices.len();
                scene.cylinder([s*(1.4+t*0.71),0.47+t*0.69,2.7-t*power*3.],r,r*2.,1,[218,214,199]);
                for v in &mut scene.vertices[start..] {v.color[3]=5.+t*0.8;}
            }
        }
    }
}

fn garden_model(scene:&mut Scene,crop:Option<f32>) {
    for s in [-1.,1.] {
        let x=s*1.26;
        scene.block([s,DECK,0.],[0.64,0.51,4.76],[126,78,43]);
        scene.block([s,1.62,0.],[0.57,0.04,4.62],[71,49,32]);
        for i in -2..=2 {
            let z=i as f32*1.2;
            scene.block([x,DECK,z],[0.088,2.29,0.09],[68,101,87]);
            let mut brace=Model::new(scene,[0.;3],0.,0.);
            brace.limb([x,3.38,z],[0.,3.92,z],[0.056;2],[0.056;2],[75,107,94]);
        }
        let start=scene.vertices.len();
        scene.face(&[[x,1.62,-2.4],[x,1.62,2.4],[x,3.38,2.4],[x,3.38,-2.4]],[136,184,184]);
        scene.face(&[[x,3.38,-2.4],[x,3.38,2.4],[0.,3.92,2.4],[0.,3.92,-2.4]],[136,184,184]);
        for quad in scene.vertices[start..].chunks_exact(6) {
            let mut pane: [DrawVertex;6] = quad.try_into().unwrap();
            for v in &mut pane { v.color[3]=6.; }
            scene.panes.push(pane);
        }
        scene.vertices.truncate(start);
        scene.block([x,3.32,0.],[0.085,0.08,4.87],[49,79,67]);
        scene.block([s*0.704,1.63,0.],[0.055,0.065,4.76],[111,74,45]);
        if let Some(p)=crop {
            for i in -3..=3 {
                let z=i as f32*0.63;
                let phase=i as f32*2.39+s;
                let growth=(p/60.).clamp(0.,1.);
                let h=0.11+growth*(0.78+0.12*phase.sin());
                let top=1.66+h;
                scene.block([s,1.66,z],[0.023,h,0.023],[54,95,42]);
                for j in 0..7 {
                    let (u,v)=(phase+j as f32*2.4).sin_cos();
                    let reach=(0.08+0.175*growth)*(1.-0.045*j as f32);
                    let y=1.66+h*(0.15+0.108*j as f32);
                    let root=[s,y,z];
                    let mid=[s+u*reach*0.53,y+reach*0.47,z+v*reach*0.53];
                    let tip=[s+u*reach,y+reach*0.29,z+v*reach];
                    for sign in [-1.,1.] {
                        let edge=[mid[0]-sign*v*reach*0.31,mid[1]-reach*0.16,mid[2]+sign*u*reach*0.31];
                        let leaf=if sign>0. {[50,108,52]} else {[69,128,56]};
                        scene.face(&[root,edge,mid],leaf);
                        scene.face(&[mid,edge,tip],leaf);
                    }
                }
                if growth>0.62 {
                    let radius=0.023+0.072*(growth-0.62)/0.38;
                    let fruit=if p>=60. {[190,48,29]} else {[113,135,58]};
                    for side in [-1.,1.] {
                        let y=top-0.14+side*0.061;
                        let mut tomato=Model::new(scene,[s+side*radius,y,z],0.,0.);
                        for (a,b,r1,r2) in [(-0.88,-0.46,0.37,0.89),(-0.46,0.32,0.89,1.),(0.32,0.81,1.,0.46)] {
                            tomato.limb([0.,a*radius,0.],[0.,b*radius,0.],[r1*radius;2],[r2*radius;2],fruit);
                        }
                        tomato.part([0.,0.79*radius,0.],[radius,0.016,radius],[48,91,36]);
                    }
                }
            }
        }
    }
}

fn journey_scenery(scene:&mut Scene,game:&Game,distance:f32) {
    let at=scene.eye[2];
    let bridge=game.bridge(at);
    if (bridge-at).abs()<distance+50. {
        scene.block([0.,-0.53,bridge],[10.35,0.54,96.],[67,66,61]);
        scene.flat(0.,-51.,bridge,176.,97.,[49,67,70]);
        for s in [-1.,1.] {
            scene.block([0.,-52.,bridge+s*48.5],[178.,52.,1.],[129,71,49]);
            scene.block([s*86.5,-52.,bridge],[1.,52.,96.],[107,65,52]);
            scene.block([s*5.,1.16,bridge],[0.14,0.15,96.],[91,58,44]);
            scene.block([s*5.,-1.42,bridge],[0.32,1.43,96.],[78,57,44]);
            for i in -12..=12 {
                let z=bridge+i as f32*4.;
                scene.block([s*5.,0.,z],[0.16,1.2,0.16],[84,56,46]);
                if i%4==0 {scene.block([s*4.,-51.,z],[1.8,50.7,2.4],[93,75,61]);}
                if i<12 {
                    let mut beam=Model::new(scene,[s*5.,0.,z],0.,0.);
                    beam.limb([0.,0.,0.],[0.,1.2,4.],[0.066;2],[0.066;2],[103,68,46]);
                }
            }
        }
    }
    for &(x,z,yaw,life) in &game.prints {
        let mut foot=Model::new(scene,[x,0.009,z],yaw,0.);
        let color=mix([205,151,96],[128,90,54],(life/5.).min(1.));
        foot.part([0.,0.,0.06],[0.142,0.009,0.18],color);
        foot.part([0.,0.,-0.096],[0.108,0.009,0.092],color);
    }
}

fn woodland(scene:&mut Scene,x:f32,y:f32,z:f32,h:f32,zone:usize) {
    let mut tree=Model::new(scene,[x,y,z],h*6.,0.);
    let height=3.1+h*3.4;
    tree.limb([0.,-0.64,0.],[0.,height*0.86,0.],[0.23;2],[0.086;2],[78,60,43]);
    if zone==3 {
        for s in [-1.,1.] {
            tree.limb([0.,height*0.47,0.],[s*1.35,height*0.72,0.],[0.137;2],[0.064;2],[78,60,43]);
            tree.limb([s,height*0.66,0.],[s,height*0.86,0.],[1.68;2],[0.65;2],[69,89,52]);
        }
        if y==0. {
            let edge=|j:i32|{
                let a=j as f32*std::f32::consts::TAU/32.;
                let r=1.6+0.27*(3.*a+z).sin()+0.19*(7.*a+x).cos();
                [x+a.cos()*r,0.014,z+a.sin()*r*0.76]
            };
            for j in 0..32{scene.face(&[[x,0.014,z],edge(j),edge(j+1)],[47,73,62]);}
        }
    } else {
        for i in 0..3 {
            let b=height*(0.21+i as f32*0.19);
            let r=height*(0.275-i as f32*0.057);
            let shade=if zone==4 && i>0 {[205,220,224]} else {[36,80+i*9,59]};
            tree.limb([0.,b,0.],[0.,b+height*0.42,0.],[r;2],[0.04;2],shade);
        }
    }
}
