//! Build script: locate the QMCkl development package, enforce the
//! supported version range, and emit the link directives (PLAN R-07,
//! R-08, spec §3).
//!
//! Lookup order:
//! 1. `QMCKL_DIR` (prefix of a QMCkl installation): its
//!    `lib/pkgconfig` directory is prepended to `PKG_CONFIG_PATH`.
//! 2. `pkg-config qmckl` (`--static` when the `static` feature or
//!    `QMCKL_STATIC=1|true` is on). The pkg-config crate emits the
//!    `cargo:rustc-link-search`/`cargo:rustc-link-lib` directives
//!    itself, including the `Libs.private` entries when linking
//!    statically.
//! 3. Fallback when pkg-config fails and `QMCKL_DIR` is set: link
//!    `$QMCKL_DIR/lib` directly and read the version from
//!    `$QMCKL_DIR/lib/pkgconfig/qmckl.pc`.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=QMCKL_DIR");
    println!("cargo:rerun-if-env-changed=QMCKL_STATIC");
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");

    let static_link = env::var("CARGO_FEATURE_STATIC").is_ok()
        || matches!(env::var("QMCKL_STATIC").as_deref(), Ok("1") | Ok("true"));

    let qmckl_dir = env::var("QMCKL_DIR").ok().filter(|s| !s.is_empty());

    // Prepend <QMCKL_DIR>/lib/pkgconfig to PKG_CONFIG_PATH, keeping the
    // existing entries (spec §3.3).
    if let Some(dir) = &qmckl_dir {
        let mut paths = vec![PathBuf::from(dir).join("lib").join("pkgconfig")];
        if let Ok(existing) = env::var("PKG_CONFIG_PATH") {
            paths.extend(env::split_paths(&existing));
        }
        if let Ok(joined) = env::join_paths(&paths) {
            // Safe: edition 2021, and the build script's own process.
            env::set_var("PKG_CONFIG_PATH", joined);
        }
    }

    let (version, source) = match pkg_config::Config::new().statik(static_link).probe("qmckl") {
        Ok(lib) => {
            // probe() already emitted the link search paths and the
            // cargo:rustc-link-lib directives (with Libs.private
            // when static). The include paths need no rustc flag:
            // src/sys.rs is hand-written, there is no bindgen.
            (lib.version, "pkg-config".to_string())
        }
        Err(err) => {
            let Some(dir) = &qmckl_dir else {
                panic!(
                    "qmckl-rs: cannot find the QMCkl development package. \
                         Set QMCKL_DIR to the QMCkl installation prefix \
                         (qmckl.pc is expected at $QMCKL_DIR/lib/pkgconfig/qmckl.pc). \
                         pkg-config error: {err}"
                );
            };
            println!("cargo:rustc-link-search=native={dir}/lib");
            if static_link {
                println!("cargo:rustc-link-lib=static=qmckl");
            } else {
                println!("cargo:rustc-link-lib=dylib=qmckl");
            }
            println!(
                "cargo:warning=qmckl-rs: pkg-config failed ({err}); linking \
                     {dir}/lib manually. Runtime library lookup (LD_LIBRARY_PATH \
                     or an rpath) is the caller's job."
            );
            let pc_path = PathBuf::from(dir)
                .join("lib")
                .join("pkgconfig")
                .join("qmckl.pc");
            let pc = pc_path.display();
            let text = std::fs::read_to_string(&pc_path).unwrap_or_else(|io_err| {
                panic!(
                    "qmckl-rs: {pc} is missing or unreadable ({io_err}); \
                         an unversioned QMCkl cannot be guarded"
                )
            });
            let version = text
                .lines()
                .find_map(|line| line.strip_prefix("Version:").map(str::trim))
                .unwrap_or_else(|| {
                    panic!(
                        "qmckl-rs: {pc} has no Version: line; an unversioned \
                             QMCkl cannot be guarded"
                    )
                })
                .to_string();
            (version, format!("manual fallback from {dir}"))
        }
    };

    // Version guard (PLAN R-08, corrected by spec §0.3.1): >= 1.2, < 2.
    // A missing or non-numeric component fails the same way.
    let mut parts = version.split('.');
    let major = parts.next().and_then(|s| s.parse::<u32>().ok());
    let minor = parts.next().and_then(|s| s.parse::<u32>().ok());
    if major != Some(1) || minor.is_none_or(|m| m < 2) {
        panic!("qmckl-rs requires QMCkl >= 1.2, < 2; found {version} (from {source})");
    }

    // DEP_* variables are only visible to *dependents* (spec §0.3.5), so
    // the crate-local copy is exported separately; Context::version()
    // reads it.
    println!("cargo:rustc-env=QMCKL_DEP_VERSION={version}");
    println!("cargo:version={version}");
}
