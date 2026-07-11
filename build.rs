fn main() {
    // esp-hal provides linkall.x (memory layout, startup, stack symbols).
    println!("cargo:rustc-link-arg-bins=-Tlinkall.x");
}
