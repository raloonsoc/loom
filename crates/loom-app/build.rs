use std::env;
use std::io;

const WINDOWS: &str = "windows";
const ICON: &str = "../../assets/brand/loom.ico";

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed={ICON}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok(WINDOWS) {
        return Ok(());
    }
    winresource::WindowsResource::new().set_icon(ICON).compile()
}
