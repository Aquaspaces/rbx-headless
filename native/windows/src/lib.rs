//! Windows Graphics Capture, bound to a window owned by the child Studio PID.
//! Frames stay in memory until calibration identifies a game viewport.
#![cfg(windows)]
use anyhow::{Context, Result, bail, ensure};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};
use windows::{
    Graphics::{
        Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession},
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
        Imaging::SoftwareBitmap,
        SizeInt32,
    },
    Storage::Streams::{Buffer, DataReader},
    Win32::{
        Foundation::{HMODULE, HWND, LPARAM, RECT},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice},
            Dxgi::IDXGIDevice,
        },
        System::WinRT::{
            Direct3D11::CreateDirect3D11DeviceFromDXGIDevice,
            Graphics::Capture::IGraphicsCaptureItemInterop, RO_INIT_MULTITHREADED, RoInitialize,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
        },
    },
    core::{BOOL, Interface, factory},
};

pub fn check() -> Result<()> {
    // The CLI owns this thread's WinRT apartment until process exit.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? }
    ensure!(
        GraphicsCaptureSession::IsSupported()?,
        "Windows Graphics Capture unavailable"
    );
    Ok(())
}
fn device() -> Result<IDirect3DDevice> {
    let mut d = None;
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut d),
            None,
            None,
        )?;
        let dxgi: IDXGIDevice = d.context("D3D11 device missing")?.cast()?;
        Ok(CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?)
    }
}

#[derive(Default)]
struct Search {
    pid: u32,
    window: Option<HWND>,
    area: i64,
}
unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
    // EnumWindows is synchronous and the Search lives for the entire call.
    unsafe {
        let state = &mut *(param.0 as *mut Search);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut r = RECT::default();
        if pid == state.pid
            && IsWindowVisible(hwnd).as_bool()
            && GetWindowRect(hwnd, &mut r).is_ok()
        {
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            let area = i64::from(w) * i64::from(h);
            if w > 400 && h > 300 && area > state.area {
                state.window = Some(hwnd);
                state.area = area
            }
        }
    }
    BOOL(1)
}
fn locate(pid: u32) -> Result<Option<HWND>> {
    let mut state = Search {
        pid,
        ..Default::default()
    };
    unsafe { EnumWindows(Some(visit), LPARAM((&mut state as *mut Search) as isize))? }
    Ok(state.window)
}

#[derive(Debug)]
struct Resized;
impl std::fmt::Display for Resized {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Studio window size changed")
    }
}
impl std::error::Error for Resized {}
struct Stream {
    window: HWND,
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    size: SizeInt32,
}
impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
impl Stream {
    fn open(window: HWND, device: &IDirect3DDevice) -> Result<Self> {
        let interop: IGraphicsCaptureItemInterop = factory::<GraphicsCaptureItem, _>()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(window)? };
        let size = item.Size()?;
        ensure!(
            (1..=8192).contains(&size.Width) && (1..=8192).contains(&size.Height),
            "Invalid window size"
        );
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            size,
        )?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsCursorCaptureEnabled(false);
        session.StartCapture()?;
        Ok(Self {
            window,
            session,
            pool,
            size,
        })
    }
    fn next(&self, pixels: &mut Vec<u8>) -> Result<bool> {
        let frame = match self.pool.TryGetNextFrame() {
            Ok(f) => f,
            // A null returned COM interface means that no frame is ready yet.
            Err(e) if e.code().is_ok() || e.code() == windows::Win32::Foundation::E_POINTER => {
                return Ok(false);
            }
            Err(e) => return Err(e.into()),
        };
        if frame.ContentSize()? != self.size {
            return Err(Resized.into());
        }
        let bitmap = SoftwareBitmap::CreateCopyFromSurfaceAsync(&frame.Surface()?)?.join()?;
        let n = (self.size.Width * self.size.Height * 4) as usize;
        let buf = Buffer::Create(n as u32)?;
        bitmap.CopyToBuffer(&buf)?;
        pixels.resize(n, 0);
        DataReader::FromBuffer(&buf)?.ReadBytes(pixels)?;
        bitmap.Close()?;
        frame.Close()?;
        Ok(true)
    }
}

// Match the client overlay in src/native/play.luau, ignoring small obstructions
// such as the Roblox menu buttons. Coordinates refer to BGRA window pixels.
fn viewport(pixels: &[u8], w: usize) -> Option<String> {
    let mut rows = vec![0usize; pixels.len() / (4 * w)];
    let mut cols = vec![0usize; w];
    for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if p[2] > 215 && p[1] < 45 && p[0] > 190 {
            rows[i / w] += 1;
            cols[i % w] += 1;
        }
    }
    fn bounds(values: &[usize], min: usize) -> Option<(usize, usize)> {
        let half = *values.iter().max()? / 2;
        if half < min / 2 {
            return None;
        }
        let start = values.iter().position(|&v| v > half)?;
        let end = values.iter().rposition(|&v| v > half)?;
        Some((start, (end + 1 - start) & !1))
    }
    let (x, width) = bounds(&cols, 120)?;
    let (y, height) = bounds(&rows, 200)?;
    if width * 3 > rows.iter().max()? * 4 || height * 3 > cols.iter().max()? * 4 {
        return None;
    }
    Some(format!("crop={width}:{height}:{x}:{y}"))
}

pub fn record(
    pid: u32,
    path: &Path,
    seconds: u32,
    delay: u32,
    fps: u32,
    timeout: Duration,
) -> Result<()> {
    let device = device()?;
    let deadline = Instant::now() + timeout;
    let mut active: Option<Stream> = None;
    let mut marker = None;
    let mut pixels = Vec::new();
    let (stream, crop) = loop {
        ensure!(
            Instant::now() < deadline,
            "Timed out waiting for Studio's Play viewport. Check sign-in and --timeout"
        );
        sleep(Duration::from_millis(65));
        let Some(hwnd) = locate(pid)? else { continue };
        if active.as_ref().is_none_or(|s| s.window != hwnd) {
            active = Some(Stream::open(hwnd, &device)?);
            marker = None;
        }
        let s = active.as_ref().unwrap();
        match s.next(&mut pixels) {
            Ok(false) => continue,
            Err(e) if e.is::<Resized>() => {
                active = None;
                continue;
            }
            Err(e) => return Err(e),
            Ok(true) => {}
        }
        if let Some(c) = viewport(&pixels, s.size.Width as usize) {
            marker = Some(c)
        } else if let Some(c) = marker.take() {
            break (active.take().unwrap(), c);
        }
    };
    let size = format!("{}x{}", stream.size.Width, stream.size.Height);
    let mut encoder = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-n",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pixel_format",
            "bgra",
            "-video_size",
            &size,
            "-framerate",
            &fps.to_string(),
            "-i",
            "pipe:0",
            "-vf",
            &crop,
            "-pix_fmt",
            "yuv420p",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "17",
            "-movflags",
            "+faststart",
        ])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    let result = (|| -> Result<()> {
        let mut pipe = encoder.stdin.take().unwrap();
        let start = Instant::now() + Duration::from_secs(delay.into());
        let mut last = Instant::now();
        let mut sent = 0;
        while sent < seconds * fps {
            if stream.next(&mut pixels)? {
                last = Instant::now()
            }
            if last.elapsed() > Duration::from_secs(3) {
                bail!("Studio stopped producing frames")
            }
            if Instant::now() < start {
                sleep(Duration::from_millis(12));
                continue;
            }
            let due = 1 + (start.elapsed().as_secs_f64() * fps as f64) as u32;
            if due <= sent {
                sleep(Duration::from_millis(2));
                continue;
            }
            ensure!(
                due - sent <= 3 * fps,
                "Video encoder fell behind. Reduce the frame rate or Studio window size"
            );
            while sent < due.min(seconds * fps) {
                pipe.write_all(&pixels)?;
                sent += 1
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = encoder.kill();
    }
    let status = encoder.wait()?;
    result?;
    ensure!(status.success(), "FFmpeg encoding failed ({status})");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolates_game_rect() {
        let mut pixels = vec![0; 800 * 600 * 4];
        assert!(viewport(&pixels, 800).is_none());
        for y in 80..520 {
            for x in 100..740 {
                let i = (y * 800 + x) * 4;
                pixels[i..i + 4].copy_from_slice(&[231, 7, 251, 255]);
            }
        }
        assert_eq!(
            viewport(&pixels, 800).as_deref(),
            Some("crop=640:440:100:80")
        );
    }
}
