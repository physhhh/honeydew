// Compiles Vital's JUCE-free synthesis core (vendored GPLv3 source, cpp/) into a static library.
use std::path::{Path, PathBuf};

fn collect_cpp(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            // The JUCE-era effects engine is dead code for us (the synth engine is `synth_engine/`).
            if path.file_name().is_some_and(|n| n == "effects_engine") {
                continue;
            }
            collect_cpp(&path, out);
        } else if path.extension().is_some_and(|e| e == "cpp") {
            out.push(path);
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=cpp");
    let mut files = Vec::new();
    collect_cpp(Path::new("cpp/src/synthesis"), &mut files);
    for name in [
        "cpp/src/common/synth_parameters.cpp",
        "cpp/src/common/synth_types.cpp",
        "cpp/src/common/line_generator.cpp",
        "cpp/vital_wt.cpp",
        "cpp/vital_wrapper.cpp",
    ] {
        files.push(PathBuf::from(name));
    }

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .opt_level(3)
        .warnings(false)
        .include("cpp/stub")
        .include("cpp/src")
        .include("cpp/src/common")
        .include("cpp/src/synthesis")
        .include("cpp/src/interface/look_and_feel")
        .include("cpp/third_party");
    for dir in [
        "framework",
        "modules",
        "producers",
        "filters",
        "modulators",
        "lookups",
        "synth_engine",
        "utilities",
        "effects",
    ] {
        build.include(format!("cpp/src/synthesis/{dir}"));
    }
    // Vital's SIMD paths: NEON on AArch64, NEON with the ARM32 reciprocal for armv7.
    match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => {
            build.define("VITAL_NEON", "1");
        }
        Ok("arm") => {
            build.define("VITAL_NEON", "1");
            build.define("NEON_ARM32", "1");
        }
        _ => {}
    }

    // Some upstream translation units rely on the application's unity build for these includes.
    for forced in ["futils.h", "memory.h", "envelope.h", "chorus_module.h"] {
        build.flag("-include").flag(forced);
    }
    for file in &files {
        build.file(file);
    }
    build.compile("vital_dsp");
}
