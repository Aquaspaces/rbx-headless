mod capture;
mod mcp;
mod native;
mod runtime;
mod supervisor;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

/// Run Luau tests against an isolated, local Roblox data model.
#[derive(Parser)]
#[command(version)]
struct Args {
    #[command(subcommand)]
    command: Option<Mode>,
    /// Test files or directories (default tests/headless)
    paths: Vec<PathBuf>,
    /// Rojo project to build once, or an existing .rbxl/.rbxlx
    #[arg(short, long, global = true, conflicts_with = "empty")]
    project: Option<PathBuf>,
    /// Skip automatic default.project.json detection
    #[arg(long, global = true)]
    empty: bool,
    /// Compile every script in the place without executing it
    #[arg(long, conflicts_with_all=["empty","eval","paths"])]
    check: bool,
    /// Run an inline Luau test
    #[arg(short, long, conflicts_with = "paths")]
    eval: Option<String>,
    /// Maximum workers for this invocation (8 shared slots)
    #[arg(short, long, default_value_t=4, value_parser=clap::value_parser!(u32).range(1..=8))]
    jobs: u32,
    /// Independent runs per test, incrementing the seed each time
    #[arg(short, long, default_value_t=1, value_parser=clap::value_parser!(u32).range(1..=10000))]
    repeat: u32,
    #[arg(long, default_value_t = 1)]
    seed: u32,
    /// Wall time limit per worker, in seconds
    #[arg(long, global=true, default_value_t=15, value_parser=clap::value_parser!(u64).range(1..=3600))]
    timeout: u64,
    /// Simulated players in each server
    #[arg(long, visible_alias="clients", default_value_t=1, value_parser=clap::value_parser!(u32).range(0..=1000))]
    players: u32,
    /// Extra virtual seconds to run background tasks after the test
    #[arg(long, default_value_t=0, value_parser=clap::value_parser!(u32).range(0..=86400))]
    duration: u32,
    /// Probability of a simulated failure per DataStore operation, 0 to 1
    #[arg(long, default_value_t=0.0, value_parser=probability)]
    datastore_error_rate: f64,
    /// Virtual milliseconds per DataStore operation
    #[arg(long, default_value_t = 0)]
    datastore_latency: u32,
    /// Virtual seconds of initial DataStore downtime
    #[arg(long, default_value_t = 0)]
    simulate_outage: u32,
    /// Maximum requests per rolling virtual minute (0 is unlimited)
    #[arg(long, default_value_t = 0)]
    datastore_budget: u32,
    /// Save a scene replay or encode an offscreen MP4 during each test
    #[arg(long, value_enum, default_value = "off", conflicts_with = "check")]
    capture: capture::Mode,
    /// Destination for unique per-test folders (default .rbx-headless). Enables MCP recording when supplied.
    #[arg(long, global = true)]
    capture_dir: Option<PathBuf>,
    /// Frames per virtual second, or target FPS for native Studio capture
    #[arg(long,global=true,default_value_t=30,value_parser=clap::value_parser!(u32).range(1..=60))]
    fps: u32,
    #[arg(long, hide = true)]
    session_worker: bool,
    /// Emit a single JSON report on stdout
    #[arg(long)]
    json: bool,
    #[arg(long, hide = true)]
    worker: bool,
}

#[derive(clap::Subcommand)]
enum Mode {
    /// Serve local agent tools over MCP stdio
    Mcp,
    /// Record real Studio Play mode on macOS or Windows (explicit opt-in)
    Native(native::Options),
    /// Render a recorded replay to a new MP4 without running Luau
    Replay {
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        /// Rotate the camera around the scene (degrees)
        #[arg(long, allow_hyphen_values = true)]
        yaw: Option<f32>,
    },
}

fn probability(value: &str) -> Result<f64, String> {
    value
        .parse::<f64>()
        .ok()
        .filter(|n| (0.0..=1.0).contains(n))
        .ok_or_else(|| "expected a probability from 0 to 1".into())
}

fn discover(path: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    if path.is_file() {
        ensure!(
            matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("luau" | "lua")
            ),
            "Expected .lua or .luau file: {}",
            path.display()
        );
        files.push(path.into());
    } else {
        for entry in fs::read_dir(path).with_context(|| format!("Reading {}", path.display()))? {
            let entry = entry?;
            let ty = entry.file_type()?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || ty.is_symlink() {
                continue;
            }
            if ty.is_dir()
                || [".test.", ".spec.", "_test."].iter().any(|part| {
                    name.ends_with(&format!("{part}luau")) || name.ends_with(&format!("{part}lua"))
                })
            {
                discover(&entry.path(), files)?;
            }
        }
    }
    Ok(())
}

fn prepare(args: &Args, temp: &Path) -> Result<Option<PathBuf>> {
    let default = Path::new("default.project.json");
    let Some(project) = args
        .project
        .as_deref()
        .or_else(|| (!args.empty && default.is_file()).then_some(default))
    else {
        return Ok(None);
    };
    ensure!(
        project.is_file(),
        "Project not found: {}",
        project.display()
    );
    match project.extension().and_then(|e| e.to_str()) {
        Some("rbxl" | "rbxlx") => Ok(Some(project.into())),
        Some("json") => {
            let place = temp.join("snapshot.rbxl");
            let mut rojo = Command::new("rojo");
            let build = rojo.arg("build").arg(project).arg("-o").arg(&place);
            supervisor::execute(build, Duration::from_secs(120))
                .context("Building project with Rojo")?;
            Ok(Some(place))
        }
        _ => anyhow::bail!("Expected a Rojo project, .rbxl or .rbxlx"),
    }
}

fn run(args: &Args) -> Result<bool> {
    let start = Instant::now();
    let temp = tempfile::Builder::new().prefix("rbx-headless-").tempdir()?;
    let mut files = Vec::new();
    if args.check {
        files.push("<check>".into());
    } else if args.eval.is_some() {
        files.push("<eval>".into());
    } else if args.paths.is_empty() {
        discover(Path::new("tests/headless"), &mut files)?;
    } else {
        for path in &args.paths {
            discover(path, &mut files)?
        }
    }
    files.sort();
    files.dedup();
    ensure!(!files.is_empty(), "No Luau tests found");
    let place = prepare(args, temp.path())?;
    ensure!(
        !args.check || place.is_some(),
        "--check requires a project or place"
    );
    let exe = env::current_exe()?;
    let total = files.len() * args.repeat as usize;
    let dir = args
        .capture_dir
        .as_deref()
        .unwrap_or(Path::new(".rbx-headless"));
    let next = AtomicUsize::new(0);
    let worker = || {
        let mut results = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= total {
                break;
            }
            let file = &files[i % files.len()];
            let seed = args.seed.wrapping_add((i / files.len()) as u32);
            let name = file.display().to_string();
            let mut command = Command::new(&exe);
            let recording = if args.capture != capture::Mode::Off {
                match capture::Job::new(args.capture, dir) {
                    Ok(job) => {
                        command
                            .arg("--capture")
                            .arg(args.capture.label())
                            .arg("--capture-dir")
                            .arg(job.path())
                            .arg("--fps")
                            .arg(args.fps.to_string());
                        Some(job)
                    }
                    Err(error) => {
                        results.push((i,json!({"test":name,"seed":seed,"passed":false,"ms":0,"log":format!("{error:#}")})));
                        continue;
                    }
                }
            } else {
                None
            };
            command
                .arg("--worker")
                .arg("--players")
                .arg(args.players.to_string())
                .arg("--seed")
                .arg(seed.to_string())
                .arg("--duration")
                .arg(args.duration.to_string())
                .arg("--datastore-error-rate")
                .arg(args.datastore_error_rate.to_string())
                .arg("--datastore-latency")
                .arg(args.datastore_latency.to_string())
                .arg("--simulate-outage")
                .arg(args.simulate_outage.to_string())
                .arg("--datastore-budget")
                .arg(args.datastore_budget.to_string());
            if let Some(p) = &place {
                command.arg("--project").arg(p);
            }
            if args.check {
                command.arg("--check");
            } else if let Some(source) = &args.eval {
                command.arg("--eval").arg(source);
            } else {
                command.arg("--").arg(file);
            }
            let begun = Instant::now();
            let output = supervisor::execute(&mut command, Duration::from_secs(args.timeout));
            let ok = output.is_ok();
            let log = output.unwrap_or_else(|err| format!("{err:#}"));
            let ms = begun.elapsed().as_millis();
            let mut row = json!({"test":name,"seed":seed,"passed":ok,"ms":ms,"log":log});
            if let Some(job) = recording {
                match job.publish() {
                    Ok(file) => row["capture"] = json!({"mode":args.capture,"path":file}),
                    Err(e) if ok => {
                        row["passed"] = json!(false);
                        row["log"] = json!(format!("{log}\n{e:#}"));
                    }
                    Err(_) => {}
                }
            }
            results.push((i, row));
        }
        results
    };
    let mut results = thread::scope(|s| {
        let handles: Vec<_> = (0..total.min(args.jobs as usize))
            .map(|_| s.spawn(worker))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect::<Vec<_>>()
    });
    results.sort_by_key(|r| r.0);
    let rows = results.into_iter().map(|r| r.1).collect::<Vec<_>>();
    let passed = rows.iter().filter(|r| r["passed"] == true).count();
    let elapsed = start.elapsed().as_millis();
    if args.json {
        println!(
            "{}",
            json!({"passed":passed,"failed":total-passed,"elapsed_ms":elapsed,"results":rows})
        );
    } else {
        for r in rows {
            println!(
                "{} {} (seed {}, {} ms)",
                if r["passed"] == true { "PASS" } else { "FAIL" },
                r["test"].as_str().unwrap(),
                r["seed"],
                r["ms"]
            );
            if let Some(path) = r["capture"]["path"].as_str() {
                println!("Saved {path}");
            }
            let log = r["log"].as_str().unwrap().trim_end();
            if !log.is_empty() {
                println!("{log}")
            }
        }
        println!("{passed}/{total} passed in {elapsed} ms");
    }
    Ok(passed == total)
}

fn main() -> ExitCode {
    let args = Args::parse();
    let result = if args.command.is_some() && args.capture != capture::Mode::Off {
        Err(anyhow::anyhow!(
            "Use --capture with a test. For MCP use set_capture."
        ))
    } else if let Some(Mode::Replay { input, output, yaw }) = &args.command {
        capture::replay(input, output, *yaw).map(|_| true)
    } else if let Some(Mode::Native(opts)) = &args.command {
        native::run(&args, opts).map(|_| true)
    } else if args.command.is_some() {
        mcp::serve(&args).map(|_| true)
    } else if args.worker || args.session_worker {
        runtime::run(&args).map(|_| true)
    } else {
        run(&args)
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            if args.json {
                println!("{}", json!({"error":format!("{error:#}")}))
            } else {
                eprintln!("{error:#}")
            }
            ExitCode::from(2)
        }
    }
}
