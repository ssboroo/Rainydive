#[cfg(windows)]
#[path="src/brand.rs"]
mod brand;

#[cfg(not(windows))]
fn main(){}
#[cfg(windows)]
fn main(){
    println!("cargo:rerun-if-changed=src/brand.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let mut data=vec![0u8,0,1,0,1,0,64,64,0,0,1,0,32,0];
    for v in [40u32+64*64*4+512,22,40,64,128,0x00200001,0,16384,0,0,0,0] {data.extend(v.to_le_bytes());}
    let pixels=brand::pixels();
    for row in pixels.chunks_exact(256).rev(){
        for p in row.chunks_exact(4){data.extend([p[2],p[1],p[0],p[3]]);}
    }
    for row in pixels.chunks_exact(256).rev(){
        for block in row.chunks_exact(32){
            data.push(block.chunks_exact(4).fold(0u8,|b,p|(b<<1)|u8::from(p[3]==0)));
        }
    }
    std::fs::create_dir_all("target").unwrap();
    std::fs::write("target/Rainydive.ico",data).unwrap();
    winresource::WindowsResource::new().set_icon("target/Rainydive.ico")
        .set("CompanyName","RAINY STUDIO").set("FileDescription","Rainydive")
        .set("ProductName","Rainydive").set("Comments","business@rainy.studio | 90220101")
        .compile().unwrap();
}
