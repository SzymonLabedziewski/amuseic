fn main() {
    // yourLyrics' loudness analyzer: one C++ translation unit on every platform.
    println!("cargo::rerun-if-changed=src/loudness_ffi.cpp");
    println!("cargo::rerun-if-changed=vendor/loudness-common/analyzer.h");
    cc::Build::new()
        .file("src/loudness_ffi.cpp")
        .cpp(true)
        .std("c++17")
        // The analyzer runs on the audio thread: never build it at -O0.
        .opt_level(2)
        .compile("amuseic_loudness");
    #[cfg(target_os = "macos")]
    println!("cargo::rustc-link-lib=framework=Accelerate");

    #[cfg(target_os = "macos")]
    {
        println!("cargo::rerun-if-changed=src/coreml_sing.mm");
        cc::Build::new()
            .file("src/coreml_sing.mm")
            .cpp(true)
            .flag("-fobjc-arc")
            .flag("-std=c++17")
            .compile("amuseic_coreml_sing");

        println!("cargo::rerun-if-changed=src/media_key_tap.mm");
        cc::Build::new()
            .file("src/media_key_tap.mm")
            .cpp(true)
            .flag("-fobjc-arc")
            .flag("-std=c++17")
            .compile("amuseic_media_key_tap");
        println!("cargo::rustc-link-lib=framework=AppKit");
        println!("cargo::rustc-link-lib=framework=ApplicationServices");
        println!("cargo::rustc-link-lib=framework=CoreML");
        println!("cargo::rustc-link-lib=framework=Foundation");

        println!("cargo::rerun-if-changed=src/cast/macos_hw_enc.c");
        cc::Build::new()
            .file("src/cast/macos_hw_enc.c")
            .opt_level(2)
            .compile("amuseic_macos_hw_enc");
        println!("cargo::rustc-link-lib=objc");
        println!("cargo::rustc-link-lib=framework=VideoToolbox");
        println!("cargo::rustc-link-lib=framework=AudioToolbox");
        println!("cargo::rustc-link-lib=framework=CoreMedia");
        println!("cargo::rustc-link-lib=framework=CoreVideo");
        println!("cargo::rustc-link-lib=framework=CoreFoundation");
    }

    #[cfg(target_os = "windows")]
    {
        println!("cargo::rerun-if-changed=src/dml_adapter.cpp");
        cc::Build::new()
            .file("src/dml_adapter.cpp")
            .cpp(true)
            .compile("amuseic_dml_adapter");
        println!("cargo::rustc-link-lib=dxgi");

        println!("cargo::rerun-if-changed=src/cast/win_hw_enc.cpp");
        cc::Build::new()
            .file("src/cast/win_hw_enc.cpp")
            .cpp(true)
            .std("c++17")
            .opt_level(2)
            .compile("amuseic_win_hw_enc");
        println!("cargo::rustc-link-lib=mfplat");
        println!("cargo::rustc-link-lib=mfuuid");
        println!("cargo::rustc-link-lib=ole32");
        println!("cargo::rustc-link-lib=oleaut32");
    }
}
