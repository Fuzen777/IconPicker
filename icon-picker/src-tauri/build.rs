fn main() {
    println!("cargo::rerun-if-changed=icons/icon.ico");
    println!("cargo::rerun-if-changed=icons/icon.png");
    println!("cargo::rerun-if-changed=icons/dev/icon.ico");
    println!("cargo::rerun-if-changed=icons/dev/32x32.png");
    tauri_build::build();
}
