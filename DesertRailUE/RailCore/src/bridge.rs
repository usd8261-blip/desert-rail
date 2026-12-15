//! C ABI. A handle lives on the UE game thread. Output spans are borrowed
//! until the next rail_frame call; UE copies them before queuing render work.
use super::{Input,Session,Slot,view::Frame};
use std::panic::{catch_unwind,AssertUnwindSafe};
use std::ffi::c_void;

struct Owner {
    session:Session,
    sandbox:Option<std::path::PathBuf>,
    healthy:bool,
}

#[unsafe(no_mangle)]
pub extern "C" fn rail_create(input_size:u32,frame_size:u32,options:u32)->*mut c_void{
    if input_size as usize!=size_of::<Input>() || frame_size as usize!=size_of::<Frame>() {
        return std::ptr::null_mut();
    }
    catch_unwind(||{
        let sandbox=(options&1!=0).then(||{
            let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            std::env::temp_dir().join(format!("rail-ue-check-{}-{stamp}",std::process::id()))
        });
        let slot=if let Some(dir)=&sandbox{Slot::at(dir)}else{Slot::user().expect("UE save directory")};
        let session=Session::new(slot,options&2!=0);
        Box::into_raw(Box::new(Owner{session,sandbox,healthy:true})).cast()
    }).unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rail_frame(handle:*mut c_void,input:*const Input,out:*mut Frame)->i32{
    let Some(owner)=(unsafe{handle.cast::<Owner>().as_mut()})else{return -1;};
    let Some(input)=(unsafe{input.as_ref()})else{return -1;};
    if !owner.healthy || out.is_null() || !(1..=8192).contains(&input.width)
        || !(1..=8192).contains(&input.height) || !input.dt.is_finite(){return -1;}
    let status=catch_unwind(AssertUnwindSafe(||{
        let session=&mut owner.session;
        if !session.step(input){return 0;}
        let cursor=session.wants_cursor();
        let Ok(frame)=session.view.build(&session.game,&session.ui,input,cursor) else{return -2;};
        unsafe{out.write(frame);}
        1
    })).unwrap_or(-3);
    if status<0{owner.healthy=false;}
    status
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rail_destroy(handle:*mut c_void){
    if handle.is_null(){return;}
    let _=catch_unwind(AssertUnwindSafe(||{
        let mut owner=unsafe{Box::from_raw(handle.cast::<Owner>())};
        if owner.healthy{owner.session.finish();}
        if let Some(dir)=owner.sandbox.take(){
            let slot=Slot::at(&dir);
            for i in 0..Slot::COUNT{let _=slot.numbered(i).delete();}
            let _=std::fs::remove_file(slot.settings_path().unwrap());
            let _=std::fs::remove_dir(dir);
        }
    }));
}
