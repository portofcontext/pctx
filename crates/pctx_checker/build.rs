//! Builds the Go shim as a static C archive and links it.
//!
//! 1. Shallow-clone `microsoft/TypeScript` at `TYPESCRIPT_TAG` into `<workspace>/.tsgo-src/<tag>`
//!    (skipped if present), so clean builds in this repository don't clone again. Outside the
//!    repository, such as a build from crates.io, it clones into `$OUT_DIR` instead.
//! 2. Copy `shim/main.go` into `tsc/internal/pctxshim/` — only `internal/` packages exist, so
//!    the shim must live inside the module tree.
//! 3. `go build -buildmode=c-archive` into `$OUT_DIR/libtsgo.a` and link it statically.
//!    No macOS frameworks needed: the shim pulls in nothing that uses CoreFoundation/Security.
//!
//! On musl, the Go runtime is built with a patch (see `musl_overlay`).
//!
//! Go is required at build time only; the resulting binary has no Go dependency.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn run(cmd: &mut Command) {
    let program = cmd.get_program().to_string_lossy().into_owned();
    let status = cmd.status().unwrap_or_else(|e| {
        panic!(
            "failed to run `{program}`: {e}. Building pctx_checker needs git and Go \
             (the version in .go-version at the repository root, 1.26 or newer) on PATH"
        )
    });
    assert!(status.success(), "{cmd:?} failed");
}

fn main() {
    println!("cargo:rerun-if-changed=TYPESCRIPT_TAG");
    println!("cargo:rerun-if-changed=shim");
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let tag = fs::read_to_string(manifest.join("TYPESCRIPT_TAG"))
        .unwrap()
        .trim()
        .to_string();
    let workspace = manifest.join("../..");
    let src = if workspace.join("Cargo.toml").exists() && workspace.join(".git").exists() {
        workspace.join(".tsgo-src")
    } else {
        out.join("tsgo-src")
    }
    .join(&tag);
    if !src.join("tsc/go.mod").exists() {
        run(Command::new("git")
            // Some TypeScript test files have paths over the Windows limit.
            .args([
                "-c",
                "core.longpaths=true",
                "clone",
                "--depth",
                "1",
                "--branch",
                &tag,
                "https://github.com/microsoft/TypeScript",
            ])
            .arg(&src));
    }
    let tsc = src.join("tsc");
    let shim = tsc.join("internal/pctxshim");
    fs::create_dir_all(&shim).unwrap();
    fs::copy(manifest.join("shim/main.go"), shim.join("main.go")).unwrap();
    let mut go = Command::new("go");
    go.arg("build");
    if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "musl" {
        go.env("CC", "musl-gcc");
        go.arg(format!("-overlay={}", musl_overlay(&out).display()));
    }
    run(go
        .current_dir(&tsc)
        .env("CGO_ENABLED", "1")
        .args(["-trimpath", "-buildmode=c-archive", "-o"])
        .arg(out.join("libtsgo.a"))
        .arg("./internal/pctxshim"));
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=tsgo");
}

/// Go's library startup hook reads `argc`/`argv` from the registers. glibc passes them to
/// `.init_array` functions, but musl doesn't, so the runtime walks a garbage pointer and crashes
/// (golang/go#13492). The patch makes library builds ignore them; with an empty `argv` the
/// runtime reads the auxiliary vector from `/proc/self/auxv` instead. Returns the overlay file.
fn musl_overlay(out: &Path) -> PathBuf {
    const ORIGINAL: &str = "func args(c int32, v **byte) {\n\targc = c\n";
    const PATCHED: &str = "var libArgs [4]*byte\n\nfunc args(c int32, v **byte) {\n\tif islibrary || isarchive {\n\t\tc, v = 0, &libArgs[0]\n\t}\n\targc = c\n";
    let goroot = Command::new("go")
        .args(["env", "GOROOT"])
        .output()
        .expect("spawn go env");
    let file = PathBuf::from(String::from_utf8(goroot.stdout).unwrap().trim())
        .join("src/runtime/runtime1.go");
    let source = fs::read_to_string(&file).unwrap();
    assert!(
        source.contains(ORIGINAL),
        "{} changed; update the musl patch in build.rs",
        file.display()
    );
    let patched = out.join("runtime1.go");
    fs::write(&patched, source.replacen(ORIGINAL, PATCHED, 1)).unwrap();
    // Debug formatting quotes and escapes the paths the way JSON does.
    let overlay = out.join("overlay.json");
    let json = format!(
        "{{\"Replace\": {{{:?}: {:?}}}}}",
        file.display().to_string(),
        patched.display().to_string()
    );
    fs::write(&overlay, json).unwrap();
    overlay
}
