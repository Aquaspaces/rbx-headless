use std::{fs, process::Command};

#[test]
fn native_capture_needs_its_own_explicit_arguments() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("existing.mp4"), b"keep").unwrap();
    for args in [
        vec!["native", "-o", "existing.mp4"],
        vec!["native", "--seconds", "0", "-o", "new.mp4"],
        vec!["native", "--empty", "-o", "new.mp4"],
        vec!["native", "--studio", "missing.exe", "-o", "new.mp4"],
        vec!["native", "-o", "new.mov"],
        vec!["--capture", "native", "--empty", "-e", "print(1)"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_rbx-headless"))
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
    }
    assert_eq!(fs::read(dir.path().join("existing.mp4")).unwrap(), b"keep");
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}
