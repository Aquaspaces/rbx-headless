use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    fs::{self, File, TryLockError},
    io::{self, Read},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use wait_timeout::ChildExt;

// Kernel locks release on exit. Never unlink a slot while another agent may own it.
pub fn acquire() -> Result<File> {
    let dir = env::temp_dir().join("rbx-headless-slots");
    fs::create_dir_all(&dir)?;
    let start = Instant::now();
    loop {
        for i in 0..8 {
            let file = File::options()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(dir.join(i.to_string()))?;
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(TryLockError::WouldBlock) => continue,
                Err(TryLockError::Error(e)) => return Err(e.into()),
            }
        }
        ensure!(
            start.elapsed() < Duration::from_secs(300),
            "No worker slot available after 5 min"
        );
        thread::sleep(Duration::from_millis(15));
    }
}

// Continue draining after the limit so verbose children cannot block on a full pipe.
fn capture(mut pipe: impl Read) -> io::Result<String> {
    let mut buf = Vec::new();
    pipe.by_ref().take(64 * 1024).read_to_end(&mut buf)?;
    let mut tail = std::collections::VecDeque::<u8>::with_capacity(16384);
    let mut chunk = [0; 8192];
    loop {
        let n = pipe.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        tail.extend(&chunk[..n]);
        tail.drain(..tail.len().saturating_sub(16384));
    }
    if !tail.is_empty() {
        buf.truncate(48 * 1024);
        buf.extend_from_slice(b"\n[output truncated]\n");
        buf.extend(tail);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

pub fn execute(command: &mut Command, timeout: Duration) -> Result<String> {
    let _slot = acquire()?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("Starting {}", command.get_program().to_string_lossy()))?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let out = thread::spawn(move || capture(stdout));
    let err = thread::spawn(move || capture(stderr));
    let status = child.wait_timeout(timeout);
    if !matches!(status, Ok(Some(_))) {
        let _ = child.kill();
        child.wait()?;
    }
    let log = out.join().unwrap()? + &err.join().unwrap()?;
    let Some(status) = status? else {
        bail!("Timed out after {}s\n{log}", timeout.as_secs())
    };
    ensure!(status.success(), "{status}\n{log}");
    Ok(log)
}
