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

/// Run on a signed-in desktop with Studio and FFmpeg installed.
#[cfg(any(target_os = "macos", windows))]
#[test]
#[ignore = "opens a temporary Roblox Studio Play session"]
fn records_demo_viewport() {
    let dir = tempfile::tempdir().unwrap();
    let movie = dir.path().join("demo.mp4");
    let result = Command::new(env!("CARGO_BIN_EXE_rbx-headless"))
        .args([
            "native",
            "-p",
            "examples/native/default.project.json",
            "--timeout",
            "60",
            "--fps",
            "30",
            "--seconds",
            "5",
            "-o",
        ])
        .arg(&movie)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let probe = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name,width,height,nb_frames,duration",
            "-of",
            "json",
        ])
        .arg(movie)
        .output()
        .unwrap();
    assert!(
        probe.status.success(),
        "{}",
        String::from_utf8_lossy(&probe.stderr)
    );
    let data: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
    let streams = data["streams"].as_array().unwrap();
    assert_eq!(streams.len(), 1);
    let stream = &streams[0];
    assert_eq!(stream["codec_name"], "h264");
    assert!(stream["width"].as_u64().unwrap() >= 200);
    assert!(stream["height"].as_u64().unwrap() >= 120);
    assert_eq!(stream["nb_frames"], "150");
    let duration = stream["duration"].as_str().unwrap().parse::<f64>().unwrap();
    assert!((duration - 5.0).abs() < 0.04);
}
