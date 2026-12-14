use super::*;
#[test]
fn stairs_and_lift(){
    let mut g=Game::with_seed(11);g.aboard=false;g.x=33.;g.z=132.;g.y=0.;g.yaw=0.;
    for _ in 0..10{g.walk(0.04,0.,1.);}
    assert!(g.x>35.);
    for _ in 0..12{g.walk(0.04,1.,0.);}
    assert!(g.z>135.);
    for floor in [1.,2.]{
        for _ in 0..34{g.walk(0.04,0.,1.);}
        assert!((g.y-(floor*3.-1.5)).abs()<0.2,"{} {}",g.x,g.y);
        for _ in 0..4{g.walk(0.04,1.,0.);}
        for _ in 0..34{g.walk(0.04,0.,-1.);}
        assert!((g.y-floor*3.).abs()<0.2,"{} {}",g.x,g.y);
        for _ in 0..4{g.walk(0.04,-1.,0.);}
    }
    g.x=44.8;g.z=132.;
    assert!(g.elevator(-1.));
    for _ in 0..40{g.road_tick(0.05);}
    assert_eq!(g.y,3.);assert!(g.road.lift.is_none());
    assert!(g.elevator(1.));for _ in 0..40{g.road_tick(0.05);}
    assert_eq!(g.y,6.);
}
#[test]
fn bag_power_and_broken_window_round_trip(){
    let mut g=Game::with_seed(7);
    g.road.bag_input(1024,680,27,73,true,true);
    g.road.bag_input(1024,680,27,132,false,false);
    g.aboard=false;g.x=42.;g.z=128.;g.y=0.;g.explore();
    assert_eq!(g.road.shards.len(),34);
    g.lamp_key(false);g.road_tick(0.1);
    assert!(g.road.charge<100.);
    g.wagons.push(Wagon::Power);g.generator=true;g.battery=100.;g.journey_tick(1.,0.);
    assert!(g.road.reserve>1.);
    let r=Game::decode(&g.encode()).unwrap();
    assert_eq!(r.road.order,[1,0,2,3,4,5,6]);
    assert_eq!(r.road.broken.len(),1);assert_eq!(r.road.reserve,g.road.reserve);
    assert_eq!(r.wagons,[Wagon::Power]);
}
#[test]
fn haven_trade_and_jobs_once(){
    let mut g=Game::with_seed(8);g.aboard=false;g.x=31.;g.z=2235.;g.water=9;
    assert!(g.in_haven());g.explore();g.explore();g.explore();assert_eq!(g.water,5);
    assert_eq!(g.road.cells,6);g.x=25.;g.z=2230.;g.metal=4;g.explore();assert_eq!(g.metal,2);
}
#[test]
fn cabin_and_storm(){
    let mut g=Game::with_seed(3);g.toggle_door();g.road_tick(1.);
    assert_eq!(g.road.door,1.);
    g.condition=20.;g.road_tick(0.1);assert!(g.road.cracked);
    g.condition=100.;g.road_tick(0.1);assert!(!g.road.cracked);
    g.storm_clock=36.;g.speed=24.;g.update(0.1,1.,0.);assert!(g.speed<24.);
}
#[test]
fn roof_and_night_events(){
    let seed=(0..1000).find(|s|mix_seed(s^1^887)%5==0).unwrap();
    let mut g=Game::with_seed(seed);
    g.day_clock=109.;g.train=45.;g.speed=10.;g.road_tick(0.1);
    assert_eq!(g.road.ghost,8.);assert!(g.road.whistle);
    g.road_tick(9.);assert_eq!(g.road.ghost,0.);
    g.road_tick(1.);assert_eq!(g.road.ghost,0.);
    g.speed=0.;g.wagons.push(Wagon::Shelter);
    g.zombies.push(Zombie::new(0.,g.train-FIRST_WAGON,4.));
    g.road_tick(0.01);assert!(g.road.thud);
    g.aboard=false;g.x=0.;g.z=g.train-FIRST_WAGON;g.y=DECK;
    g.loot_seed=(0..1000).find(|s|mix_seed(s^1)%3==0).unwrap();
    g.toggle_rest();assert!(g.road.dream>0.);
    g.toggle_rest();g.road_tick(0.01);assert_eq!(g.road.dream,0.);
}
#[test]
fn guest_cannot_write_host_snapshot(){
    let mut g=Game::with_seed(5);g.road.net=2;
    let slot=save::Slot::isolated();let mut ui=crate::ui::Ui::new(&slot);
    assert!(!ui.save(&g,&slot,true));assert!(slot.read().unwrap().is_none());
}