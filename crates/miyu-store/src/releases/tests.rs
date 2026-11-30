use super::*;

#[test]
fn a_program_in_a_release_folder_has_a_top_and_a_stable_entry() {
    let exe = Path::new("/home/alice/.local/lib/miyu/releases/2026.11.1/miyu");
    assert_eq!(
        top_of(exe),
        Some(PathBuf::from("/home/alice/.local/lib/miyu"))
    );
    assert_eq!(
        stable(exe),
        PathBuf::from("/home/alice/.local/lib/miyu/current/miyu")
    );
}

#[test]
fn other_installs_are_left_as_they_are() {
    for exe in [
        "/usr/lib/miyu/miyu",
        "/home/alice/.local/lib/miyu/miyu",
        "/Applications/Miyu.app/Contents/MacOS/miyu",
        "/releases/miyu",
        "miyu",
    ] {
        let exe = Path::new(exe);
        assert_eq!(top_of(exe), None, "{}", exe.display());
        assert_eq!(stable(exe), exe);
    }
}
