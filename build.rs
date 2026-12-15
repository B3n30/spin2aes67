fn main() {
    println!("cargo:rerun-if-changed=src/packet.c");
    cc::Build::new().file("src/packet.c").compile("packet");
}
