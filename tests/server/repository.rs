//! An invariant about the repository rather than about the code in it.

use std::process::Command;

/// `src/storage` was once ignored by a pattern written for another directory. Every check
/// stayed green, because each ran where the files already were, and a clean clone did not
/// build. A pattern for one directory at the root starts with a slash.
#[test]
fn tracks_every_file_under_src() {
    let arguments = ["ls-files", "--others", "--ignored", "--exclude-standard", "--", "src", "tests"];
    let Ok(output) = Command::new("git").args(arguments).current_dir(env!("CARGO_MANIFEST_DIR")).output() else {
        return;
    };
    assert_eq!(String::from_utf8_lossy(&output.stdout), "", "git ignores these files, so a clone will not build");
}

/// Every path the image writes to by default is on its volume: the rest belongs to root,
/// and the server runs as another user.
#[test]
fn the_image_writes_only_to_its_volume() {
    let dockerfile = include_str!("../../Dockerfile");
    let (_, runtime) = dockerfile.split_once(" AS runtime").expect("a runtime stage");
    assert!(runtime.contains("VOLUME [\"/data\"]"));
    for default in ["STORAGE_DIR=/data/", "DATABASE_URL=file:/data/"] {
        assert!(runtime.contains(default), "{default} is not a default of the runtime stage");
    }
}
