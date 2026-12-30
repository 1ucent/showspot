//! Embeds the Showspot icon + version info into showspot.exe.
//!
//! On the GNU toolchain this needs `windres` (GNU binutils) plus a C
//! preprocessor it can call (`gcc`), neither of which rust-mingw ships; when
//! they are missing a cargo warning is printed and the build continues without
//! the resource, so the app still builds everywhere.
//!
//! Tools needed on PATH for the GNU toolchain: `windres`, `ar`, and a `gcc`
//! (the preprocessor windres shells out to).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/showspot.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon/showspot.ico");
    res.set("FileDescription", "Showspot - hotspot dashboard");
    res.set("ProductName", "Showspot");
    res.set("LegalCopyright", "MIT licensed");
    res.set("OriginalFilename", "showspot.exe");
    if let Err(err) = res.compile() {
        println!("cargo:warning=icon/version resource not embedded: {err}");
    }
}
