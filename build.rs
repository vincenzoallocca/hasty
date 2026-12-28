fn main() {
    println!("cargo:rerun-if-changed=assets");
    // Loaded only when the bar asks for suggestions: starting costs nothing more.
    println!("cargo:rustc-link-arg-bins=/DELAYLOAD:winhttp.dll");
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
    embed_resource::compile("assets/app.rc", embed_resource::NONE);
}
