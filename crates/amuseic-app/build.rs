mod build_qml_preprocess;

use cxx_qt_build::{CxxQtBuilder, QmlModule};
use std::path::{Path, PathBuf};
use std::process::Command;

fn qmake_query(var: &str) -> Option<String> {
    let candidates: Vec<String> = match std::env::var("QMAKE") {
        Ok(q) if !q.trim().is_empty() => vec![q],
        _ => vec!["qmake6".to_string(), "qmake".to_string()],
    };
    for qmake in candidates {
        let Ok(out) = Command::new(&qmake).args(["-query", var]).output() else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !val.is_empty() {
            return Some(val);
        }
    }
    None
}

fn host_tool_name(tool: &str) -> String {
    let suffix = std::env::consts::EXE_SUFFIX;
    if suffix.is_empty() || tool.ends_with(suffix) {
        tool.to_string()
    } else {
        format!("{tool}{suffix}")
    }
}

fn find_qt_tool(tool: &str, env_override: &str) -> PathBuf {
    if let Ok(p) = std::env::var(env_override)
        && !p.trim().is_empty()
    {
        return PathBuf::from(p);
    }
    let tool_exe = host_tool_name(tool);
    for key in ["QT_HOST_BINS", "QT_HOST_LIBEXECS"] {
        if let Some(dir) = qmake_query(key) {
            for name in [&tool_exe, tool] {
                let candidate = Path::new(&dir).join(name);
                if candidate.exists() {
                    return candidate;
                }
            }
        }
        if let Ok(dir) = std::env::var(key) {
            for name in [&tool_exe, tool] {
                let candidate = Path::new(&dir).join(name);
                if candidate.exists() {
                    return candidate;
                }
            }
        }
    }
    if let Ok(qt_dir) = std::env::var("QT_DIR") {
        for name in [&tool_exe, tool] {
            for sub in [
                format!("bin/{name}"),
                format!("libexec/{name}"),
                format!("share/qt/libexec/{name}"),
            ] {
                let candidate = Path::new(&qt_dir).join(sub);
                if candidate.exists() {
                    return candidate;
                }
            }
        }
    }
    PathBuf::from(tool_exe)
}

fn find_qsb() -> PathBuf {
    find_qt_tool("qsb", "QSB_PATH")
}

fn compile_shaders(manifest_dir: &Path, out_dir: &Path) -> Vec<(String, PathBuf)> {
    let shaders_src_dir = manifest_dir.join("shaders");
    let shaders_out_dir = out_dir.join("shaders");
    std::fs::create_dir_all(&shaders_out_dir).expect("create OUT_DIR/shaders");
    println!("cargo::rerun-if-changed={}", shaders_src_dir.display());

    let shader_files = [
        "mesh_fullscreen.vert",
        "mesh_rotate.vert",
        "mesh_rotate.frag",
        "mesh_blur.frag",
        "mesh_pinch.vert",
        "mesh_pinch.frag",
        "plus_lighter.frag",
        "rounded_mask.frag",
        "marquee_fade.frag",
        "frosted_pill.frag",
        "glass_blur.frag",
        "kawase_quad.vert",
        "kawase_down.frag",
        "kawase_up.frag",
        "rect_shadow.frag",
    ];

    let qsb = find_qsb();
    let mut compiled = Vec::with_capacity(shader_files.len());

    for name in shader_files {
        let src = shaders_src_dir.join(name);
        println!("cargo::rerun-if-changed={}", src.display());
        let qsb_name = format!("{name}.qsb");
        let dst = shaders_out_dir.join(&qsb_name);

        bake_shader(&qsb, &src, &dst);
        compiled.push((qsb_name, dst));
    }

    compiled
}

// Runs qsb unless dst is already newer than src; an unconditional bake
// rewrites the .qsb on every build and dirties the build script.
fn bake_shader(qsb: &Path, src: &Path, dst: &Path) {
    if is_newer_or_equal(dst, src) {
        return;
    }
    let status = Command::new(qsb)
        .args(["--glsl", "300es,330", "--hlsl", "50", "--msl", "12", "-o"])
        .arg(dst)
        .arg(src)
        .status()
        .unwrap_or_else(|e| {
            panic!(
                "Failed to invoke Qt Shader Baker (`{}`) for {}: {e}. \
                 Install Qt 6.7+ Shader Tools or set QSB_PATH.",
                qsb.display(),
                src.display()
            )
        });
    assert!(
        status.success(),
        "qsb failed with exit code {:?} while compiling {}",
        status.code(),
        src.display()
    );
}

fn is_newer_or_equal(dst: &Path, src: &Path) -> bool {
    match (
        dst.metadata().and_then(|m| m.modified()),
        src.metadata().and_then(|m| m.modified()),
    ) {
        (Ok(d), Ok(s)) => d >= s,
        _ => false,
    }
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let workspace_dir = manifest_dir.parent().unwrap().parent().unwrap();
    let icons_dir = workspace_dir.join("assets").join("icons");
    let plartwork_dir = workspace_dir.join("assets").join("plartwork");
    let qmldir_path = manifest_dir.join("qml").join("singletons").join("qmldir");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let qrc_path = out_dir.join("amuseic_resources.qrc");
    println!("cargo::rerun-if-changed=build_qml_preprocess.rs");
    println!("cargo::rerun-if-changed={}", icons_dir.display());
    println!("cargo::rerun-if-changed={}", plartwork_dir.display());
    println!("cargo::rerun-if-changed={}", qmldir_path.display());

    let compiled_shaders = compile_shaders(&manifest_dir, &out_dir);

    let preprocessed_qml_dir = out_dir.join("preprocessed_qml");
    std::fs::create_dir_all(&preprocessed_qml_dir).expect("create preprocessed_qml dir");

    let mut qrc = String::from("<RCC>\n    <qresource prefix=\"/qt/qml/com/amuseic/app\">\n");
    qrc.push_str(&format!(
        "        <file alias=\"qml/singletons/qmldir\">{}</file>\n",
        qmldir_path.display()
    ));
    qrc.push_str("    </qresource>\n    <qresource prefix=\"/shaders\">\n");
    for (qsb_name, qsb_path) in &compiled_shaders {
        qrc.push_str(&format!(
            "        <file alias=\"{qsb_name}\">{}</file>\n",
            qsb_path.display()
        ));
    }
    qrc.push_str("    </qresource>\n    <qresource prefix=\"/icons\">\n");

    let processed_icons_dir = out_dir.join("processed_icons");
    std::fs::create_dir_all(&processed_icons_dir).expect("create processed_icons dir");

    if icons_dir.exists() {
        let mut entries: Vec<_> = std::fs::read_dir(&icons_dir)
            .expect("assets/icons directory must exist")
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "svg"))
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let p = entry.path();
            let name = p.file_name().unwrap().to_string_lossy();
            let mut svg = std::fs::read_to_string(&p).expect("read svg");
            if !svg.contains("fill=\"#") && !svg.contains("fill=\"none\"") {
                svg = svg.replacen("<svg ", "<svg fill=\"#ffffff\" ", 1);
            }
            let dest = processed_icons_dir.join(name.as_ref());
            if std::fs::read_to_string(&dest)
                .map(|existing| existing != svg)
                .unwrap_or(true)
            {
                std::fs::write(&dest, svg).expect("write processed svg");
            }
            qrc.push_str(&format!(
                "        <file alias=\"{name}\">{}</file>\n",
                dest.display()
            ));
        }
    }
    let app_icon_png = workspace_dir
        .join("bundle")
        .join("linux")
        .join("com.amuseic.app.png");
    if app_icon_png.exists() {
        println!("cargo::rerun-if-changed={}", app_icon_png.display());
        qrc.push_str(&format!(
            "        <file alias=\"app-icon.png\">{}</file>\n",
            app_icon_png.display()
        ));
    }
    let app_icon_ico = workspace_dir
        .join("bundle")
        .join("windows")
        .join("Amuseic.ico");
    if app_icon_ico.exists() {
        println!("cargo::rerun-if-changed={}", app_icon_ico.display());
        qrc.push_str(&format!(
            "        <file alias=\"app-icon.ico\">{}</file>\n",
            app_icon_ico.display()
        ));
    }
    qrc.push_str("    </qresource>\n    <qresource prefix=\"/plartwork\">\n");
    if plartwork_dir.exists() {
        let mut entries: Vec<_> = std::fs::read_dir(&plartwork_dir)
            .expect("assets/plartwork directory must be readable")
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let p = entry.path();
            println!("cargo::rerun-if-changed={}", p.display());
            let name = p.file_name().unwrap().to_string_lossy();
            qrc.push_str(&format!(
                "        <file alias=\"{name}\">{}</file>\n",
                p.display()
            ));
        }
    }
    qrc.push_str("    </qresource>\n    <qresource prefix=\"/qt/qml/com/amuseic/app\">\n");

    const QML_FILES: &[&str] = &[
        "qml/Main.qml",
        "qml/singletons/Theme.qml",
        "qml/singletons/Typography.qml",
        "qml/singletons/Strings.qml",
        "qml/singletons/Router.qml",
        "qml/components/SvgIcon.qml",
        "qml/components/Spinner.qml",
        "qml/components/MarqueeText.qml",
        "qml/components/ArtworkImage.qml",
        "qml/components/LockupCard.qml",
        "qml/components/ShelfGrid.qml",
        "qml/components/PowerSwooshShelf.qml",
        "qml/components/CircleLockupShelf.qml",
        "qml/components/TwoRowLockupShelf.qml",
        "qml/components/TopSearchLockupShelf.qml",
        "qml/components/HeroShelf.qml",
        "qml/components/SongGridShelf.qml",
        "qml/components/MoreToExploreShelf.qml",
        "qml/components/TrackRow.qml",
        "qml/components/TrackSelection.qml",
        "qml/components/ContextMenu.qml",
        "qml/components/AppleQueueView.qml",
        "qml/components/FrostedPillBackdrop.qml",
        "qml/components/GlassBackdrop.qml",
        "qml/components/RectShadow.qml",
        "qml/components/CssGradientLayer.qml",
        "qml/components/Spinner.qml",
        "qml/components/YouLyDynamicBkg.qml",
        "qml/components/ArtistViewportBackdrop.qml",
        "qml/components/SeeAllShelfView.qml",
        "qml/pages/HomePage.qml",
        "qml/pages/LibraryPage.qml",
        "qml/pages/CatalogPage.qml",
        "qml/pages/SearchPage.qml",
        "qml/pages/DetailPage.qml",
        "qml/overlays/AuthOAuthModal.qml",
        "qml/overlays/LocaleSwitcherModal.qml",
        "qml/overlays/SettingsModal.qml",
        "qml/overlays/ThemeInspectorOverlay.qml",
        "qml/overlays/settings/SettingsInsetGroup.qml",
        "qml/overlays/settings/SettingsRowSep.qml",
        "qml/overlays/settings/SettingsSectionTitle.qml",
        "qml/overlays/settings/SettingsExpandRow.qml",
        "qml/overlays/settings/SettingsSortableListRow.qml",
        "qml/overlays/settings/SettingsPopupSelectRow.qml",
        "qml/overlays/settings/SettingsSwitchRow.qml",
        "qml/overlays/settings/SettingsInlineSliderRow.qml",
        "qml/overlays/settings/SettingsButtonRow.qml",
        "qml/overlays/settings/SettingsGeneralSection.qml",
        "qml/overlays/settings/SettingsAudioSection.qml",
        "qml/overlays/settings/SettingsEqSection.qml",
        "qml/overlays/settings/SettingsLyricsSection.qml",
        "qml/overlays/settings/SettingsAppearanceSection.qml",
        "qml/overlays/settings/SettingsIntegrationsSection.qml",
        "qml/overlays/settings/SettingsAdvancedSection.qml",
        "qml/overlays/FullscreenPlayer.qml",
        "qml/overlays/MiniPlayerWindow.qml",
        "qml/overlays/VideoPlayer.qml",
        "qml/overlays/CastPickerModal.qml",
        "qml/overlays/CastTvView.qml",
        "qml/overlays/CastLocalWindow.qml",
        "qml/overlays/SocialProfileEditorModal.qml",
        "qml/overlays/FindFriendsModal.qml",
        "qml/overlays/ArtistBioModal.qml",
        "qml/overlays/MaxPinsModal.qml",
        "qml/overlays/ExplicitContentModal.qml",
        "qml/overlays/NewPlaylistModal.qml",
        "qml/overlays/EditPlaylistModal.qml",
        "qml/overlays/NewFolderModal.qml",
        "qml/chrome/NavigationSidebar.qml",
        "qml/chrome/TopMobileHeader.qml",
        "qml/chrome/LcdDisplay.qml",
        "qml/chrome/VolumeControl.qml",
        "qml/chrome/Footer.qml",
        "qml/chrome/PlayerBar.qml",
        "qml/chrome/SearchBarOverlay.qml",
        "qml/chrome/UpNextDrawer.qml",
        "qml/chrome/LyricsDrawer.qml",
        "qml/chrome/LinuxWindowControls.qml",
    ];
    for qml in QML_FILES {
        println!("cargo::rerun-if-changed={qml}");
        let src_path = manifest_dir.join(qml);
        let raw = std::fs::read_to_string(&src_path)
            .unwrap_or_else(|e| panic!("Failed to read {qml}: {e}"));
        let processed = build_qml_preprocess::preprocess_qml(&raw);
        let dest_path = preprocessed_qml_dir.join(qml);
        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent).expect("create preprocessed qml parent dir");
        }
        let should_write = std::fs::read_to_string(&dest_path)
            .map(|existing| existing != processed)
            .unwrap_or(true);
        if should_write {
            std::fs::write(&dest_path, &processed)
                .unwrap_or_else(|e| panic!("Failed to write preprocessed {qml}: {e}"));
        }
        qrc.push_str(&format!(
            "        <file alias=\"{qml}\">{}</file>\n",
            dest_path.display()
        ));
    }
    const JS_FILES: &[&str] = &["qml/js/ShelfScroll.js", "qml/js/MediaFormat.js"];
    for js in JS_FILES {
        println!("cargo::rerun-if-changed={js}");
        let src_path = manifest_dir.join(js);
        qrc.push_str(&format!(
            "        <file alias=\"{js}\">{}</file>\n",
            src_path.display()
        ));
    }
    qrc.push_str("    </qresource>\n</RCC>\n");
    // Only rewrite when content changed: cxx-qt-build tracks this file, so an
    // unconditional write makes every build dirty and recompile the app.
    let qrc_changed = std::fs::read_to_string(&qrc_path)
        .map(|existing| existing != qrc)
        .unwrap_or(true);
    if qrc_changed {
        std::fs::write(&qrc_path, qrc).expect("write generated qrc");
    }

    let qml_module = QmlModule::new("com.amuseic.app")
        .version(1, 0)
        .depend("com.amuseic.lyrics");

    let mut builder = CxxQtBuilder::new_qml_module(qml_module)
        .qrc(&qrc_path)
        .qt_module("Gui")
        .qt_module("Network")
        .qt_module("Multimedia")
        .qt_module("Quick")
        .qt_module("QuickControls2")
        .qt_module("Svg")
        .files(["src/bridge.rs"]);

    if target_os == "linux" {
        builder = builder.qt_module("DBus");
    }

    println!("cargo::rerun-if-changed=src/cast_tv_encoder.h");
    println!("cargo::rerun-if-changed=src/cast_tv_encoder.cpp");
    println!("cargo::rerun-if-changed=src/debug_input.cpp");
    println!("cargo::rerun-if-changed=src/youly_rhi_bkg.h");
    println!("cargo::rerun-if-changed=src/youly_rhi_bkg.cpp");
    println!("cargo::rerun-if-changed=src/macos_window.h");
    println!("cargo::rerun-if-changed=src/macos_window.mm");
    println!("cargo::rerun-if-changed=src/platform_window.cpp");

    let info_plist_path = workspace_dir
        .join("bundle")
        .join("macos")
        .join("Info.plist");
    println!("cargo::rerun-if-changed={}", info_plist_path.display());

    if target_os == "macos" {
        println!("cargo::rustc-link-lib=framework=Cocoa");
        println!("cargo::rustc-link-lib=framework=IOKit");
        if info_plist_path.exists() {
            println!(
                "cargo::rustc-link-arg=-Wl,-sectcreate,__TEXT,__info_plist,{}",
                info_plist_path.display()
            );
        }
    } else if target_os == "windows" {
        println!("cargo::rustc-link-lib=user32");
        let win_rc = workspace_dir
            .join("bundle")
            .join("windows")
            .join("amuseic.rc");
        let win_ico = workspace_dir
            .join("bundle")
            .join("windows")
            .join("Amuseic.ico");
        println!("cargo::rerun-if-changed={}", win_rc.display());
        println!("cargo::rerun-if-changed={}", win_ico.display());
        if win_rc.exists() && win_ico.exists() {
            compile_windows_resources(&win_rc, &out_dir, &target_env);
        }
    } else if target_os == "linux" {
        println!("cargo::rustc-link-arg=-Wl,-u,cxx_qt_init_qml_module_com_amuseic_lyrics");
        println!("cargo::rustc-link-arg=-Wl,-u,cxx_qt_init_crate_amuseic_lyrics");
    }

    let moc = find_qt_tool("moc", "MOC_PATH");
    let moc_out = out_dir.join("moc_youly_rhi_bkg.cpp");
    let moc_status = Command::new(&moc)
        .arg(manifest_dir.join("src/youly_rhi_bkg.h"))
        .arg("-o")
        .arg(&moc_out)
        .status()
        .unwrap_or_else(|e| panic!("Failed to run Qt moc (`{}`): {e}", moc.display()));
    assert!(moc_status.success(), "moc failed on src/youly_rhi_bkg.h");

    let moc_cast_out = out_dir.join("moc_cast_tv_encoder.cpp");
    let moc_cast_status = Command::new(&moc)
        .arg(manifest_dir.join("src/cast_tv_encoder.h"))
        .arg("-o")
        .arg(&moc_cast_out)
        .status()
        .unwrap_or_else(|e| panic!("Failed to run Qt moc (`{}`): {e}", moc.display()));
    assert!(
        moc_cast_status.success(),
        "moc failed on src/cast_tv_encoder.h"
    );

    let mut private_includes = Vec::new();
    if let Some(qt_ver) = qmake_query("QT_VERSION") {
        if let Some(libs_dir) = qmake_query("QT_INSTALL_LIBS") {
            let fw_priv = PathBuf::from(libs_dir)
                .join("QtGui.framework")
                .join("Headers")
                .join(&qt_ver)
                .join("QtGui");
            if fw_priv.exists() {
                private_includes.push(fw_priv);
            }
        }
        if let Some(hdrs_dir) = qmake_query("QT_INSTALL_HEADERS") {
            let inc_priv = PathBuf::from(hdrs_dir)
                .join("QtGui")
                .join(&qt_ver)
                .join("QtGui");
            if inc_priv.exists() {
                private_includes.push(inc_priv);
            }
        }
    }

    builder = unsafe {
        builder.cc_builder(move |cc| {
            cc.cpp(true);
            if target_env == "msvc" {
                cc.flag("/std:c++17").flag("/Zc:__cplusplus");
            } else {
                cc.flag_if_supported("-std=c++17");
            }
            cc.file("src/youly_rhi_bkg.cpp")
                .file(&moc_out)
                .file("src/cast_tv_encoder.cpp")
                .file("src/debug_input.cpp")
                .file(&moc_cast_out)
                .include("src")
                .includes(&private_includes);
            if target_os == "macos" {
                cc.file("src/macos_window.mm");
            } else {
                cc.file("src/platform_window.cpp");
            }
        })
    };

    builder.build();
}

fn find_windows_rc() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("RC_PATH") {
        let p = PathBuf::from(explicit);
        if p.exists() {
            return Some(p);
        }
    }
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits_root = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(&kits_root) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for ver_dir in versions.into_iter().rev() {
            for arch in ["x64", "arm64", "x86"] {
                let cand = ver_dir.join(arch).join("rc.exe");
                if cand.exists() {
                    return Some(cand);
                }
            }
        }
    }
    for tool in ["llvm-rc.exe", "llvm-rc"] {
        if Command::new(tool).arg("/h").output().is_ok() {
            return Some(PathBuf::from(tool));
        }
    }
    None
}

fn compile_windows_resources(rc_path: &Path, out_dir: &Path, target_env: &str) {
    let rc_dir = rc_path.parent().unwrap_or_else(|| Path::new("."));
    if target_env == "msvc" {
        let res_out = out_dir.join("amuseic.res");
        if let Some(rc_exe) = find_windows_rc() {
            let is_llvm_rc = rc_exe
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.to_ascii_lowercase().starts_with("llvm-rc"));
            let mut cmd = Command::new(&rc_exe);
            cmd.current_dir(rc_dir);
            if !is_llvm_rc {
                cmd.arg("/nologo");
            }
            let status = cmd
                .arg("/fo")
                .arg(&res_out)
                .arg("/I")
                .arg(rc_dir)
                .arg(rc_path)
                .status()
                .unwrap_or_else(|e| panic!("Failed to run rc.exe (`{}`): {e}", rc_exe.display()));
            assert!(status.success(), "rc.exe failed on {}", rc_path.display());
            println!("cargo::rustc-link-arg={}", res_out.display());
        } else {
            println!(
                "cargo::warning=rc.exe not found; Windows executable icon/version resource was not embedded."
            );
        }
    } else {
        let res_out = out_dir.join("amuseic_res.o");
        let windres = std::env::var("WINDRES")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "windres".to_owned());
        let status = Command::new(&windres)
            .current_dir(rc_dir)
            .arg("-I")
            .arg(rc_dir)
            .arg("-i")
            .arg(rc_path)
            .arg("-o")
            .arg(&res_out)
            .status();
        match status {
            Ok(st) if st.success() => {
                println!("cargo::rustc-link-arg={}", res_out.display());
            }
            _ => {
                println!(
                    "cargo::warning={windres} not found or failed; Windows executable icon/version resource was not embedded."
                );
            }
        }
    }
}
