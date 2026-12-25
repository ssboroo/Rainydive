pub fn pixels()->Vec<u8>{
    let mut pixels=Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            let a=x as f32-31.5;
            let b=y as f32-31.5;
            let inside=(a.abs()-17.).max(0.).hypot((b.abs()-17.).max(0.))<=15.;
            let drop=if b< -4. {a.abs()<(b+24.)*0.91}else{a.hypot(b-3.)<19.};
            let bars=[(-9.,5.),(0.,0.),(9.,-6.)].iter().any(|&(dx,top)|{
                (a-dx+(b-4.)*0.22).hypot(b-b.clamp(top,10.))<2.7
            });
            pixels.extend_from_slice(if !inside{&[0,0,0,0]}else if drop&&!bars{&[255,255,255,255]}else{&[23,100,255,255]});
        }
    }
    pixels
}
