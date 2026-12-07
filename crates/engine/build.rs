// On Android the audio output (cpal's oboe backend) is C++: link the NDK's C++ runtime
// into the app's library, or it fails to load ("cannot locate symbol __cxa_pure_virtual").
// Named for the linker (the NDK clang finds them in its sysroot), not bundled by rustc.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-lib=c++_static");
        println!("cargo:rustc-link-lib=c++abi");
    }
}
