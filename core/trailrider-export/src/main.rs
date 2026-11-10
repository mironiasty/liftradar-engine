//! Writes every model the core builds as a binary glTF, to look at in a glTF viewer or Blender:
//!
//!     cargo run -p trailrider-export [-- <folder>]
//!
//! The folder is shared/models unless given. The engines don't read these files; they take the
//! meshes from the core as it runs (docs/core-plan.md, step 2c).

use std::path::PathBuf;
use std::{env, fs, process};

fn main() {
    let out =
        env::args_os().nth(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shared/models"));
    if let Err(err) = fs::create_dir_all(&out) {
        eprintln!("can't make {}: {err}", out.display());
        process::exit(1);
    }
    let mut bytes = 0;
    let models = trailrider_export::models();
    for (name, glb) in &models {
        let path = out.join(format!("{name}.glb"));
        if let Err(err) = fs::write(&path, glb) {
            eprintln!("can't write {}: {err}", path.display());
            process::exit(1);
        }
        bytes += glb.len();
    }
    eprintln!("{} models, {:.1} MB, in {}", models.len(), bytes as f64 / 1e6, out.display());
}
