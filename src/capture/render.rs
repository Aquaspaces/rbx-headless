//! A windowless orthographic renderer for server-side test geometry.
use super::{Part, Sample, Scene};
use anyhow::{Context, Result, ensure};
use glam::{Mat3, Vec3, vec3};
use std::{
    io::Write,
    path::Path,
    process::{Child, Command, Stdio},
};
const W: usize = 1280;
const H: usize = 720;

pub(super) struct Movie {
    child: Child,
    framing: Option<(Vec3, f32)>,
    yaw: Option<f32>,
    rgb: Vec<u8>,
    depth: Vec<f32>,
}

impl Movie {
    pub(super) fn new(path: &Path, fps: u32, yaw: Option<f32>) -> Result<Self> {
        let child = Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-n",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-s",
                "1280x720",
                "-framerate",
            ])
            .arg(fps.to_string())
            .args([
                "-i",
                "pipe:0",
                "-an",
                "-c:v",
                "libx264",
                "-threads",
                "2",
                "-preset",
                "veryfast",
                "-crf",
                "17",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-f",
                "mp4",
            ])
            .arg(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .context("Rendering requires ffmpeg with libx264 on PATH")?;
        Ok(Self {
            child,
            framing: None,
            yaw,
            rgb: vec![0; W * H * 3],
            depth: vec![0.; W * H],
        })
    }
    pub(super) fn push(&mut self, sample: &Sample) -> Result<()> {
        let s = &sample.scene;
        let cam = Camera::new(s, &mut self.framing, self.yaw);
        self.depth.fill(f32::NEG_INFINITY);
        for (y, row) in self
            .rgb
            .as_chunks_mut::<{ W * 3 }>()
            .0
            .iter_mut()
            .enumerate()
        {
            let t = (y * 24 / H) as u8;
            for px in row.as_chunks_mut::<3>().0 {
                px.copy_from_slice(&[207 + t, 220 + t, 230 + t]);
            }
        }
        // Draw transparent geometry back to front after solid geometry.
        let mut order: Vec<_> = s.parts.iter().collect();
        order.sort_by(|a, b| match (a.opacity < 1., b.opacity < 1.) {
            (true, true) => cam.depth(a).total_cmp(&cam.depth(b)),
            (x, y) => x.cmp(&y),
        });
        for p in order {
            let t = p.transform;
            let rot = Mat3::from_cols_array(t[3..].try_into().unwrap()).transpose();
            let basis = rot * Mat3::from_diagonal(Vec3::from(p.size) * 0.5);
            let center = Vec3::from_slice(&t);
            let pos = cam.project(center);
            let radius = Vec3::from(p.size).length() * 0.5 * cam.scale;
            if pos.x + radius < 0.
                || pos.x - radius > W as f32
                || pos.y + radius < 0.
                || pos.y - radius > H as f32
            {
                continue;
            }
            let color = Vec3::from(p.color).clamp(Vec3::ZERO, Vec3::ONE) * 255.;
            // The origin is on the slope of a wedge, so use an interior point.
            let interior = if p.shape == "Wedge" {
                basis * vec3(0., -0.25, 0.25)
            } else {
                Vec3::ZERO
            };
            mesh(&p.shape, |a, b, c| {
                let [a, b, c] = [a, b, c].map(|v| basis * v);
                let mut normal = (b - a).cross(c - a).normalize_or_zero();
                if normal.dot(a - interior) < 0. {
                    normal = -normal
                }
                if normal.dot(cam.axes.row(2)) <= 0. {
                    return;
                }
                let sun = normal.dot(vec3(-0.38, 0.84, 0.38)).max(0.);
                let shade = color * (0.64 + 0.47 * sun) + vec3(5., 7., 11.) * (1. - sun);
                let verts = [a, b, c].map(|v| cam.project(center + v));
                self.triangle(verts, shade, p.opacity.clamp(0., 1.));
            });
        }
        let pipe = self.child.stdin.as_mut().unwrap();
        for _ in 0..sample.frames {
            pipe.write_all(&self.rgb)
                .context("FFmpeg stopped accepting frames. Check libx264 support")?;
        }
        Ok(())
    }
    fn triangle(&mut self, [a, b, c]: [Vec3; 3], color: Vec3, alpha: f32) {
        let min = a.min(b).min(c).floor().max(Vec3::ZERO);
        let max = a
            .max(b)
            .max(c)
            .ceil()
            .min(vec3(W as f32, H as f32, f32::MAX));
        let u = b - a;
        let v = c - a;
        let det = u.x * v.y - v.x * u.y;
        if det.abs() < 1e-6 || !det.is_finite() {
            return;
        }
        let dx = vec3(v.y, -u.y, u.y - v.y) / det;
        let dy = vec3(-v.x, u.x, v.x - u.x) / det;
        for y in min.y as usize..max.y as usize {
            let mut bary = Vec3::Z + dx * (min.x + 0.5 - a.x) + dy * (y as f32 + 0.5 - a.y);
            for x in min.x as usize..max.x as usize {
                if bary.min_element() >= -0.00001 {
                    let i = y * W + x;
                    let z = a.z + u.z * bary.x + v.z * bary.y;
                    if z > self.depth[i] {
                        self.depth[i] = z;
                        let px = &mut self.rgb[i * 3..][..3];
                        for k in 0..3 {
                            px[k] = (color[k] * alpha + px[k] as f32 * (1. - alpha)) as u8
                        }
                    }
                }
                bary += dx;
            }
        }
    }
    pub(super) fn finish(mut self) -> Result<()> {
        self.child.stdin.take();
        let status = self.child.wait()?;
        ensure!(
            status.success(),
            "FFmpeg failed ({status}). Check libx264 support"
        );
        Ok(())
    }
}
impl Drop for Movie {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
struct Camera {
    axes: Mat3,
    center: Vec3,
    scale: f32,
}
impl Camera {
    fn new(scene: &Scene, framing: &mut Option<(Vec3, f32)>, yaw: Option<f32>) -> Self {
        let (sy, cy) = yaw.or(scene.yaw).unwrap_or(34.).to_radians().sin_cos();
        let (sp, cp) = scene.pitch.unwrap_or(28.).to_radians().sin_cos();
        let axes = Mat3::from_cols(
            vec3(cy, 0., -sy),
            vec3(sy * sp, -cp, cy * sp),
            vec3(sy * cp, sp, cy * cp),
        )
        .transpose();
        if framing.is_none() && !scene.parts.is_empty() {
            let mut lo = Vec3::splat(f32::INFINITY);
            let mut hi = -lo;
            for p in &scene.parts {
                let t = p.transform;
                let rot = Mat3::from_cols_array(t[3..].try_into().unwrap()).transpose();
                let extent = (axes * rot).abs() * Vec3::from(p.size) * 0.5;
                let pos = axes * Vec3::from_slice(&t);
                lo = lo.min(pos - extent);
                hi = hi.max(pos + extent);
            }
            let size = hi - lo;
            *framing = Some((
                axes.transpose() * ((lo + hi) * 0.5),
                1.25 * size.y.max(size.x * H as f32 / W as f32).max(8.),
            ));
        }
        let (center, h) = framing.unwrap_or((Vec3::ZERO, 16.));
        Self {
            axes,
            center: scene.center.map(Vec3::from).unwrap_or(center),
            scale: H as f32 / scene.height.unwrap_or(h),
        }
    }
    fn depth(&self, p: &Part) -> f32 {
        self.axes.row(2).dot(Vec3::from_slice(&p.transform))
    }
    fn project(&self, p: Vec3) -> Vec3 {
        self.axes * (p - self.center) * self.scale + vec3(W as f32 * 0.5, H as f32 * 0.5, 0.)
    }
}
fn mesh(shape: &str, mut tri: impl FnMut(Vec3, Vec3, Vec3)) {
    if shape == "Cylinder" || shape == "Ball" {
        let ball = shape == "Ball";
        let rings = if ball { 12 } else { 1 };
        let point = |i: usize, j: usize| {
            let (y, z) = (std::f32::consts::TAU * i as f32 / 24.).sin_cos();
            let (x, r) = if ball {
                (std::f32::consts::PI * (j as f32 / rings as f32 - 0.5)).sin_cos()
            } else {
                (2. * j as f32 - 1., 1.)
            };
            vec3(x, y * r, z * r)
        };
        for i in 0..24 {
            for j in 0..rings {
                let (a, b, c, d) = (
                    point(i, j),
                    point(i + 1, j),
                    point(i + 1, j + 1),
                    point(i, j + 1),
                );
                tri(a, b, c);
                tri(a, c, d);
                if !ball {
                    tri(-Vec3::X, a, b);
                    tri(Vec3::X, c, d);
                }
            }
        }
    } else {
        let vertices: [Vec3; 8] = std::array::from_fn(|i| {
            let x = if i & 1 == 0 { -1. } else { 1. };
            let y = if i & 2 == 0 { -1. } else { 1. };
            let z = if i & 4 == 0 && !(shape == "Wedge" && y > 0.) {
                -1.
            } else {
                1.
            };
            vec3(x, y, z)
        });
        for [a, b, c, d] in [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ] {
            tri(vertices[a], vertices[b], vertices[c]);
            tri(vertices[a], vertices[c], vertices[d]);
        }
    }
}
