#[cfg(feature = "qt")]
fn main() {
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

    // Runs qsb unless dst is already newer than src; an unconditional bake
    // rewrites the .qsb on every build and dirties the build script.
    fn bake_shader(qsb: &Path, src: &Path, dst: &Path) {
        let up_to_date = match (
            dst.metadata().and_then(|m| m.modified()),
            src.metadata().and_then(|m| m.modified()),
        ) {
            (Ok(d), Ok(s)) => d >= s,
            _ => false,
        };
        if up_to_date {
            return;
        }
        let status = Command::new(qsb)
            .args(["--glsl", "300es,330", "--hlsl", "50", "--msl", "12", "-o"])
            .arg(dst)
            .arg(src)
            .status()
            .unwrap_or_else(|e| panic!("Failed to invoke qsb for {}: {e}", src.display()));
        assert!(
            status.success(),
            "qsb failed with exit code {:?} while compiling {}",
            status.code(),
            src.display()
        );
    }

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    let shaders_src_dir = manifest_dir.join("shaders");
    let shaders_out_dir = out_dir.join("shaders");
    std::fs::create_dir_all(&shaders_out_dir).expect("create OUT_DIR/shaders");
    println!("cargo::rerun-if-changed={}", shaders_src_dir.display());

    let shader_files = [
        "syllable_mask.frag",
        "text_blur.frag",
        "text_blur_rhi.vert",
        "text_blur_rhi.frag",
        "yourlyrics_tint.frag",
    ];
    let qsb = find_qt_tool("qsb", "QSB_PATH");

    let mut qrc = String::from("<RCC>\n    <qresource prefix=\"/amuseic_lyrics/shaders\">\n");
    for name in shader_files {
        let src = shaders_src_dir.join(name);
        println!("cargo::rerun-if-changed={}", src.display());
        let qsb_name = format!("{name}.qsb");
        let dst = shaders_out_dir.join(&qsb_name);

        bake_shader(&qsb, &src, &dst);
        qrc.push_str(&format!(
            "        <file alias=\"{qsb_name}\">{}</file>\n",
            dst.display()
        ));
    }
    qrc.push_str("    </qresource>\n");

    // Official yourLyrics Qt port shaders at exact upstream `qrc:/shaders/...` paths
    println!("cargo::rerun-if-env-changed=YOURLYRICS_QT_DIR");
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| manifest_dir.clone());
    let official_dir = std::env::var("YOURLYRICS_QT_DIR")
        .ok()
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.join("src/lyrics/lyriclineitem.cpp").exists())
        .or_else(|| {
            [
                workspace_root.join("vendor/yourlyrics"),
                manifest_dir.join("vendor/yourlyrics"),
                manifest_dir.join("vendor/yourlyrics_qt"),
            ]
            .into_iter()
            .find(|p| p.join("src/lyrics/lyriclineitem.cpp").exists())
        })
        .unwrap_or_else(|| {
            panic!(
                "Could not locate official yourLyrics Qt port. Keep `crates/amuseic-lyrics/vendor/yourlyrics_qt` or set YOURLYRICS_QT_DIR."
            )
        });
    let official_shaders_dir = official_dir.join("assets/shaders");
    let official_shaders_out = out_dir.join("official_shaders");
    std::fs::create_dir_all(&official_shaders_out).expect("create OUT_DIR/official_shaders");
    let official_shader_files = [
        "default_300es.vert",
        "word_sweep.vert",
        "word_sweep.frag",
        "lyrics_blend.frag",
        "line_blur.frag",
    ];
    qrc.push_str("    <qresource prefix=\"/shaders\">\n");
    for name in official_shader_files {
        let src = official_shaders_dir.join(name);
        println!("cargo::rerun-if-changed={}", src.display());
        let qsb_name = format!("{name}.qsb");
        let dst = official_shaders_out.join(&qsb_name);
        bake_shader(&qsb, &src, &dst);
        qrc.push_str(&format!(
            "        <file alias=\"{qsb_name}\">{}</file>\n",
            dst.display()
        ));
    }
    qrc.push_str("    </qresource>\n");

    // Unmodified official QML sources
    qrc.push_str("    <qresource prefix=\"/yourlyrics_qt/qml\">\n");
    for (alias, rel_candidates) in [
        (
            "LyricsColumn.qml",
            &["qml/lyrics/LyricsColumn.qml", "qml/LyricsColumn.qml"][..],
        ),
        (
            "LyricsSpinner.qml",
            &["qml/lyrics/LyricsSpinner.qml", "qml/LyricsSpinner.qml"][..],
        ),
        ("Theme.qml", &["qml/Theme.qml"][..]),
    ] {
        let qml_src = rel_candidates
            .iter()
            .map(|rel| official_dir.join(rel))
            .find(|p| p.exists())
            .unwrap_or_else(|| panic!("Missing official yourLyrics QML file {alias}"));
        println!("cargo::rerun-if-changed={}", qml_src.display());
        qrc.push_str(&format!(
            "        <file alias=\"{alias}\">{}</file>\n",
            qml_src.display()
        ));
    }
    qrc.push_str("    </qresource>\n</RCC>\n");

    let qrc_path = out_dir.join("amuseic_lyrics_resources.qrc");
    // Only rewrite when content changed: cxx-qt-build tracks this file, so an
    // unconditional write makes every build dirty and recompile the app.
    let qrc_changed = std::fs::read_to_string(&qrc_path)
        .map(|existing| existing != qrc)
        .unwrap_or(true);
    if qrc_changed {
        std::fs::write(&qrc_path, qrc).expect("write amuseic_lyrics_resources.qrc");
    }

    println!("cargo::rerun-if-changed=src/text_layout_metrics.h");
    println!("cargo::rerun-if-changed=src/text_layout_metrics.cpp");
    println!("cargo::rerun-if-changed=src/text_blur_rhi.h");
    println!("cargo::rerun-if-changed=src/text_blur_rhi.cpp");

    let official_src_dir = official_dir.join("src");
    let official_lyrics_dir = official_src_dir.join("lyrics");
    let official_line_h = official_lyrics_dir.join("lyriclineitem.h");
    let official_line_cpp = official_lyrics_dir.join("lyriclineitem.cpp");
    let official_spring_h = official_lyrics_dir.join("lyricsspringengine.h");
    let official_spring_cpp = official_lyrics_dir.join("lyricsspringengine.cpp");
    let official_springs_h = official_lyrics_dir.join("lyricssprings.h");
    let official_springs_cpp = official_lyrics_dir.join("lyricssprings.cpp");
    let official_parser_h = official_lyrics_dir.join("lyricsparser.h");
    let official_parser_cpp = official_lyrics_dir.join("lyricsparser.cpp");

    println!("cargo::rerun-if-changed=src/yourlyrics_bridge.h");
    println!("cargo::rerun-if-changed=src/yourlyrics_bridge.cpp");
    println!("cargo::rerun-if-changed={}", official_line_h.display());
    println!("cargo::rerun-if-changed={}", official_line_cpp.display());
    println!("cargo::rerun-if-changed={}", official_spring_h.display());
    println!("cargo::rerun-if-changed={}", official_spring_cpp.display());
    println!("cargo::rerun-if-changed={}", official_springs_h.display());
    println!("cargo::rerun-if-changed={}", official_springs_cpp.display());
    println!("cargo::rerun-if-changed={}", official_parser_h.display());
    println!("cargo::rerun-if-changed={}", official_parser_cpp.display());

    let moc = find_qt_tool("moc", "MOC_PATH");
    let moc_headers = [
        (
            manifest_dir.join("src/text_blur_rhi.h"),
            "moc_text_blur_rhi.cpp",
        ),
        (official_line_h.clone(), "moc_lyriclineitem.cpp"),
        (official_spring_h.clone(), "moc_lyricsspringengine.cpp"),
        (
            manifest_dir.join("src/yourlyrics_bridge.h"),
            "moc_yourlyrics_bridge.cpp",
        ),
    ];
    let mut moc_outputs = Vec::new();
    for (hdr_path, out_name) in moc_headers {
        let out_path = out_dir.join(out_name);
        let status = Command::new(&moc)
            .arg("-I")
            .arg(&official_src_dir)
            .arg("-I")
            .arg(&official_lyrics_dir)
            .arg(&hdr_path)
            .arg("-o")
            .arg(&out_path)
            .status()
            .unwrap_or_else(|e| {
                panic!(
                    "Failed to run Qt moc (`{}`) on {}: {e}",
                    moc.display(),
                    hdr_path.display()
                )
            });
        assert!(status.success(), "moc failed on {}", hdr_path.display());
        moc_outputs.push(out_path);
    }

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

    let mut builder = CxxQtBuilder::new_qml_module(
        QmlModule::new("com.amuseic.lyrics")
            .version(1, 0)
            .qml_file("qml/LyricsView.qml")
            .qml_file("qml/YouLyLyricsView.qml")
            .qml_file("qml/YourLyricsView.qml"),
    )
    .qrc(&qrc_path)
    .qt_module("Gui")
    .qt_module("Quick")
    .qt_module("QuickControls2")
    .files(["src/qt_bridge.rs"]);

    builder = unsafe {
        builder.cc_builder(move |cc| {
            cc.cpp(true);
            if target_env == "msvc" {
                cc.flag("/std:c++20")
                    .flag("/Zc:__cplusplus")
                    .flag("/utf-8")
                    .define("_USE_MATH_DEFINES", None);
            } else {
                cc.flag_if_supported("-std=c++20");
            }
            cc.file("src/text_layout_metrics.cpp")
                .file("src/text_blur_rhi.cpp")
                .file(&official_line_cpp)
                .file(&official_spring_cpp)
                .file(&official_springs_cpp)
                .file(&official_parser_cpp)
                .file("src/yourlyrics_bridge.cpp")
                .include("src")
                .include(&official_src_dir)
                .include(&official_lyrics_dir)
                .includes(&private_includes);
            for moc_file in &moc_outputs {
                cc.file(moc_file);
            }
        })
    };

    builder.build();
}

#[cfg(not(feature = "qt"))]
fn main() {}
