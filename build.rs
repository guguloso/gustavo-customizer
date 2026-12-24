fn main() {
    // a versao do arquivo acompanha a do Cargo.toml
    let v = std::env::var("CARGO_PKG_VERSION").unwrap();
    let rc = format!("{}/app.rc", std::env::var("OUT_DIR").unwrap());
    std::fs::write(&rc, std::fs::read_to_string("res/app.rc").unwrap().replace("4,0,0,0", &format!("{},0", v.replace('.', ","))).replace("\"4.0\"", &format!("\"{v}\""))).unwrap();
    let o = format!("{}/app.o", std::env::var("OUT_DIR").unwrap());
    // no Linux o windres tem o nome comprido; no Windows (MSYS2) vale o curto
    let w = ["x86_64-w64-mingw32-windres", "windres"].into_iter().find(|w| std::process::Command::new(w).arg("--version").output().is_ok()).expect("instale o mingw-w64");
    assert!(std::process::Command::new(w).args(["-I", "res", &rc, "-o", &o]).status().unwrap().success());
    println!("cargo:rustc-link-arg-bins={o}");
    println!("cargo:rerun-if-changed=res");
}
