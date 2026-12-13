fn main() {
    // Add the .def so XInputGetStateEx is also exported at ordinal 100 (Unity uses it
    // to read the Guide button).
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let def = format!("{}\\xinput1_4.def", manifest);
    println!("cargo:rustc-link-arg=/DEF:{}", def);
    println!("cargo:rerun-if-changed=xinput1_4.def");
}
