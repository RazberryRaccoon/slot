//! Builds RetroAchievements' rcheevos (MIT, vendored in `rcheevos/`): the rc_client runtime,
//! its request builders, md5 and the libretro memory-map helper. No hashing of files (slot
//! hashes GB/GBC/GBA ROMs itself), no disc or zip code, no RAIntegration.
fn main() {
    let root = std::path::Path::new("rcheevos");
    let mut files = Vec::new();
    for dir in ["src/rcheevos", "src/rapi"] {
        for entry in std::fs::read_dir(root.join(dir)).expect("rcheevos sources") {
            let path = entry.expect("entry").path();
            if path.extension().is_some_and(|e| e == "c") {
                files.push(path);
            }
        }
    }
    for f in [
        "src/rc_client.c",
        "src/rc_compat.c",
        "src/rc_util.c",
        "src/rc_version.c",
        "src/rc_libretro.c",
        "src/rhash/md5.c",
        "src/rhash/hash.c",
        "src/rhash/hash_rom.c",
    ] {
        files.push(root.join(f));
    }
    files.sort();
    files.push(std::path::PathBuf::from("shim.c"));
    let mut build = cc::Build::new();
    build
        .include(root.join("include"))
        .include(root.join("src"))
        .files(&files)
        .define("RC_DISABLE_LUA", None)
        .define("RC_HASH_NO_DISC", None)
        .define("RC_HASH_NO_ENCRYPTED", None)
        .define("RC_HASH_NO_ZIP", None)
        .warnings(false)
        .opt_level(2);
    build.compile("rcheevos");
    println!("cargo:rerun-if-changed=rcheevos");
    println!("cargo:rerun-if-changed=shim.c");
}
