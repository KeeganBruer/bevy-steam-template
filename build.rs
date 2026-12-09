//! Copies `assets/` next to the built executable so the game also works when the exe is run
//! directly (double-click, Steam library shortcut) instead of through `cargo run`.

use std::{
    fs,
    path::{Path, PathBuf},
};

fn main() {
    println!("cargo:rerun-if-changed=assets");

    // OUT_DIR is target/<profile>/build/<pkg>-<hash>/out, so the profile dir is 3 levels up.
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo"));
    let profile_dir = out_dir
        .ancestors()
        .nth(3)
        .expect("OUT_DIR has the expected layout");

    copy_dir(Path::new("assets"), &profile_dir.join("assets"));
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create assets directory");
    for entry in fs::read_dir(src).expect("read assets directory") {
        let entry = entry.expect("read assets entry");
        let target = dst.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy asset");
        }
    }
}
