fn main() {
    println!("cargo:rerun-if-changed=locales");
    let config = slint_build::CompilerConfiguration::new().with_bundled_translations("locales");
    slint_build::compile_with_config("ui/main.slint", config).unwrap();
}
