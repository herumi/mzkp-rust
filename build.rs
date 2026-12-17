use std::env;
use std::path::PathBuf;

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
    let mzkp_dir = mzkp_dir.canonicalize().unwrap_or_else(|_| {
        panic!(
            "{} is not found: run git submodule update --init --recursive or set MZKP_DIR",
            mzkp_dir.display()
        )
    });
    let mcl_dir = match env::var_os("MCL_DIR") {
        Some(d) => PathBuf::from(d),
        None => mzkp_dir.join("src").join("mcl"),
    };
    let mcl_dir = mcl_dir
        .canonicalize()
        .unwrap_or_else(|_| panic!("{} is not found: set MCL_DIR", mcl_dir.display()));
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
