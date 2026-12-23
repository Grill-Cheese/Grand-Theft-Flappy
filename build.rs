fn main() {
    cc::Build::new()
        .cpp(true)
        .include("sdk")
        .file("src/windows.cpp")
        .flag("/std:c++17")
        .compile("host");
    for lib in [
        "user32",
        "gdi32",
        "xinput9_1_0",
        "xaudio2",
        "ole32",
        "winmm",
        "hid",
        "cfgmgr32",
    ] {
        println!("cargo:rustc-link-lib={lib}")
    }
    println!("cargo:rerun-if-changed=src/windows.cpp");
    println!("cargo:rerun-if-changed=src/dualsense.hpp");
    println!("cargo:rerun-if-changed=sdk");
}
