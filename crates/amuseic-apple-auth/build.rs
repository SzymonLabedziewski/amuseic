use std::env;
use std::path::PathBuf;
use std::process::Command;

fn run_cmake(args: &[&str]) {
    let status = Command::new("cmake")
        .args(args)
        .status()
        .expect("failed to invoke cmake");
    if !status.success() {
        panic!("cmake {:?} failed with status {status}", args);
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let cpp_dir = manifest_dir.join("cpp");
    let sdk_dir = manifest_dir.join("../../vendor/apple-auth");
    println!(
        "cargo:rerun-if-changed={}",
        cpp_dir.join("CMakeLists.txt").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        cpp_dir.join("sap_bridge.cpp").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        sdk_dir.join("include/apple_auth/client_c_api.h").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        sdk_dir.join("src/client/apple_plist.cpp").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        sdk_dir.join("src/client/store.cpp").display()
    );

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let build_dir = out_dir.join("cmake-build");
    let install_dir = out_dir.join("cmake-install");
    let profile = if env::var("PROFILE").as_deref() == Ok("release") {
        "Release"
    } else {
        "Debug"
    };

    let mut configure_args = vec![
        "-S".to_string(),
        cpp_dir.to_string_lossy().into_owned(),
        "-B".to_string(),
        build_dir.to_string_lossy().into_owned(),
        format!("-DCMAKE_INSTALL_PREFIX={}", install_dir.display()),
        format!("-DCMAKE_BUILD_TYPE={profile}"),
    ];
    if let Ok(arch) = env::var("CARGO_CFG_TARGET_ARCH")
        && env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
    {
        let osx_arch = match arch.as_str() {
            "aarch64" => "arm64",
            "x86_64" => "x86_64",
            other => other,
        };
        configure_args.push(format!("-DCMAKE_OSX_ARCHITECTURES={osx_arch}"));
    }
    let configure_refs: Vec<&str> = configure_args.iter().map(String::as_str).collect();
    run_cmake(&configure_refs);

    let build_dir_str = build_dir.to_string_lossy().into_owned();
    let jobs = env::var("NUM_JOBS").unwrap_or_else(|_| "4".to_string());
    run_cmake(&[
        "--build",
        &build_dir_str,
        "--config",
        profile,
        "--parallel",
        &jobs,
    ]);
    run_cmake(&["--install", &build_dir_str, "--config", profile]);

    let lib_dir = install_dir.join("lib");
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-lib=static=apple_auth_sdk");
    println!("cargo:rustc-link-lib=static=mbedx509");
    println!("cargo:rustc-link-lib=static=mbedcrypto");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" {
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
        println!("cargo:rustc-link-lib=c++");
    } else if target_os == "windows" {
        println!("cargo:rustc-link-lib=static=plist");
    } else {
        println!("cargo:rustc-link-lib=static=plist");
        println!("cargo:rustc-link-lib=stdc++");
    }
}
