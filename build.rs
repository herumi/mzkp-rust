use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn has_feature(name: &str) -> bool {
    // Cargo sets CARGO_FEATURE_<name> where <name> is in upper case and '-' is replaced by '_'
    let name = name.to_uppercase().replace('-', "_");
    env::var_os(format!("CARGO_FEATURE_{}", name)).is_some()
}

fn main() {
    // (feature, MCL_FP_BIT, MCL_FR_BIT, MCL_USE_GRUMPKIN, the IVC, Groth16)
    let tbl = [
        ("bn254", "256", "256", "1", true, true),
        ("bls12-381", "384", "256", "0", false, true),
        ("bn382", "384", "384", "2", true, false),
    ];
    let selected: Vec<_> = tbl.iter().filter(|t| has_feature(t.0)).collect();
    if selected.len() != 1 {
        panic!(
            "choose exactly one of the features bn254 (default), bls12-381 and bn382 \
             (use default-features = false for bls12-381 and bn382)"
        );
    }
    let (_, fp_bit, fr_bit, grumpkin, ivc, groth16) = *selected[0];

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    // MZKP_DIR: the directory of mzkp (default: the submodule mzkp)
    // MCL_DIR: the directory of mcl (default: src/mcl of mzkp)
    println!("cargo:rerun-if-env-changed=MZKP_DIR");
    println!("cargo:rerun-if-env-changed=MCL_DIR");
    let mzkp_dir = match env::var_os("MZKP_DIR") {
        Some(d) => PathBuf::from(d),
        None => manifest.join("mzkp"),
    };
    // A relative path is resolved from the current directory of build.rs (the directory of Cargo.toml).
    // Don't use canonicalize(): on Windows it returns a verbatim path (\\?\C:\...),
    // which CMake passes to ml64 as //?/C:/... and ml64 takes it for a command-line option.
    let mzkp_dir = std::path::absolute(&mzkp_dir).unwrap();
    if !mzkp_dir.join("src").join("mzkp.cpp").exists() {
        panic!(
            "{} is not found: run git submodule update --init --recursive or set MZKP_DIR",
            mzkp_dir.display()
        );
    }
    let mcl_dir = match env::var_os("MCL_DIR") {
        Some(d) => PathBuf::from(d),
        None => mzkp_dir.join("src").join("mcl"),
    };
    let mcl_dir = std::path::absolute(&mcl_dir).unwrap();
    if !mcl_dir.join("CMakeLists.txt").exists() {
        panic!("{} is not found: set MCL_DIR", mcl_dir.display());
    }
    println!("cargo:rerun-if-changed=native/CMakeLists.txt");
    println!("cargo:rerun-if-changed={}", mzkp_dir.join("src").display());
    println!(
        "cargo:rerun-if-changed={}",
        mzkp_dir.join("include").display()
    );
    println!("cargo:rerun-if-changed={}", mcl_dir.join("src").display());
    println!(
        "cargo:rerun-if-changed={}",
        mcl_dir.join("include").display()
    );

    println!("cargo:rustc-check-cfg=cfg(mcl_grumpkin)");
    if grumpkin != "0" {
        println!("cargo:rustc-cfg=mcl_grumpkin");
    }

    if env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default() == "wasm32" {
        build_wasm(&mzkp_dir, &mcl_dir, fp_bit, fr_bit, grumpkin, ivc, groth16);
        return;
    }

    let on_off = |b: bool| if b { "ON" } else { "OFF" };
    let mut config = cmake::Config::new("native");
    config
        // The provers are too slow without the optimization, so the native code is always a release build.
        .profile("Release")
        .define("MZKP_DIR", &mzkp_dir)
        .define("MZKP_MCL_DIR", &mcl_dir)
        .define("MZKP_IVC", on_off(ivc))
        .define("MZKP_GROTH16", on_off(groth16))
        .define("MCL_FP_BIT", fp_bit)
        .define("MCL_FR_BIT", fr_bit)
        .define("MCL_USE_GRUMPKIN", grumpkin)
        .build_target("mzkp");
    // On non-x86_64 targets mcl compiles LLVM IR (*.ll) with clang++ (see build.rs of mcl-rust).
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if target_arch != "x86_64" {
        config.define("CMAKE_CXX_COMPILER", "clang++");
    }
    // On x86_64 Windows prefer clang-cl, which makes faster code than cl (see build.rs of mcl-rust).
    // The Visual Studio generator ignores CMAKE_CXX_COMPILER, so select the ClangCL toolset;
    // it uses clang-cl of Visual Studio (the component "C++ Clang tools for Windows"), not the one in PATH.
    // A generator given by CMAKE_GENERATOR is left as it is.
    let target = env::var("TARGET").unwrap_or_default();
    if target.ends_with("-msvc") {
        // mcl uses the static CRT (/MT) by default; Rust uses the DLL one (/MD) unless crt-static is enabled.
        // native/CMakeLists.txt uses the same runtime for mzkp.
        let features = env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default();
        if !features.split(',').any(|f| f == "crt-static") {
            config.define("MCL_MSVC_RUNTIME_DLL", "ON");
        }
    }
    println!("cargo:rerun-if-env-changed=CMAKE_GENERATOR");
    if target == "x86_64-pc-windows-msvc" && env::var_os("CMAKE_GENERATOR").is_none() {
        if find_msvc_tools::find_tool(&target, "clang-cl.exe").is_some() {
            // cmake-rs drops its default host=x64 when a toolset is given.
            config.generator_toolset("ClangCL,host=x64");
        } else {
            println!(
                "cargo:warning=clang-cl of Visual Studio is not found: mcl and mzkp are built by cl \
                 (slower). Install \"C++ Clang tools for Windows\" of Visual Studio."
            );
        }
    }
    let dst = config.build();
    let lib_dir = dst.join("build").join("lib");
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    // multi-config generators (Visual Studio) put the libraries in a subdirectory
    println!(
        "cargo:rustc-link-search=native={}",
        lib_dir.join("Release").display()
    );
    println!("cargo:rustc-link-lib=static=mzkp");
    println!("cargo:rustc-link-lib=static=mcl");
}

// wasm32-wasip1: compile the sources by clang++ of wasi-sdk without CMake.
// mzkp needs the STL and the exceptions, so libc++, libc++abi and libunwind of wasi-sdk (the variant with the exceptions) are linked.
// WASI_SDK_PATH: the directory of wasi-sdk
fn build_wasm(
    mzkp_dir: &Path,
    mcl_dir: &Path,
    fp_bit: &str,
    fr_bit: &str,
    grumpkin: &str,
    ivc: bool,
    groth16: bool,
) {
    let target = env::var("TARGET").unwrap();
    if target != "wasm32-wasip1" {
        panic!("the wasm target is wasm32-wasip1 only (not {})", target);
    }
    println!("cargo:rerun-if-env-changed=WASI_SDK_PATH");
    let sdk = PathBuf::from(
        env::var_os("WASI_SDK_PATH").expect("set WASI_SDK_PATH to the directory of wasi-sdk"),
    );
    let bin = sdk.join("bin");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let mut srcs = vec![
        mcl_dir.join("src").join("fp.cpp"),
        mzkp_dir.join("src").join("common.cpp"),
    ];
    if ivc {
        srcs.push(mzkp_dir.join("src").join("mzkp.cpp"));
    }
    if groth16 {
        srcs.push(mzkp_dir.join("src").join("groth16.cpp"));
    }
    let mut children = Vec::new();
    let mut objs = Vec::new();
    for src in &srcs {
        let obj = out_dir.join(src.file_stem().unwrap()).with_extension("o");
        let child = Command::new(bin.join("clang++"))
            .args([
                "--target=wasm32-wasip1",
                "-std=c++17",
                "-O3",
                "-DNDEBUG",
                "-fwasm-exceptions",
                "-mllvm",
                "-wasm-use-legacy-eh=false",
                "-DMCL_DONT_USE_OPENSSL",
                // the random generator of mcl calls cryptoGetRandomValues of src/lib.rs instead of opening /dev/urandom
                "-DMCL_USE_WEB_CRYPTO_API",
            ])
            .arg(format!("-DMCL_FP_BIT={}", fp_bit))
            .arg(format!("-DMCL_FR_BIT={}", fr_bit))
            .arg(format!("-DMCL_USE_GRUMPKIN={}", grumpkin))
            .arg("-I")
            .arg(mcl_dir.join("include"))
            .arg("-I")
            .arg(mcl_dir.join("src"))
            .arg("-I")
            .arg(mzkp_dir.join("include"))
            .arg("-c")
            .arg("-o")
            .arg(&obj)
            .arg(src)
            .spawn()
            .expect("failed to run clang++ of wasi-sdk");
        children.push((src, child));
        objs.push(obj);
    }
    for (src, mut child) in children {
        let status = child.wait().unwrap();
        assert!(status.success(), "failed to compile {}", src.display());
    }
    let lib = out_dir.join("libmzkp.a");
    let _ = std::fs::remove_file(&lib);
    let status = Command::new(bin.join("llvm-ar"))
        .arg("crs")
        .arg(&lib)
        .args(&objs)
        .status()
        .expect("failed to run llvm-ar of wasi-sdk");
    assert!(status.success(), "llvm-ar failed");

    let eh = sdk
        .join("share")
        .join("wasi-sysroot")
        .join("lib")
        .join("wasm32-wasip1")
        .join("eh");
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-search=native={}", eh.display());
    println!("cargo:rustc-link-lib=static=mzkp");
    println!("cargo:rustc-link-lib=static=c++");
    println!("cargo:rustc-link-lib=static=c++abi");
    println!("cargo:rustc-link-lib=static=unwind");
}
