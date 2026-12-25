pub fn pixels()->Vec<u8> {
    let mut rgba = Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            let a = (x as f32 - 31.5).abs();
            let b = (y as f32 - 31.5).abs();
            let inside = (a-17.).max(0.).hypot((b-17.).max(0.)) <= 15.;
            let wave = [(-14.,6.),(0.,16.),(14.,6.)].iter().any(|&(dx,h)| {
                let t = y as f32-32.;
                (x as f32-32.-dx+t*0.24).hypot((t.abs()-h).max(0.)) <= 3.6
            });
            rgba.extend_from_slice(if !inside { &[0,0,0,0] } else if wave { &[255,255,255,255] } else { &[23,70,255,255] });
        }
    }
    rgba
}
