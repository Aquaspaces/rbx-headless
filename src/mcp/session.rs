use crate::{Args, prepare, supervisor};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    env, fs,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Worker {
    child: Child,
    input: ChildStdin,
    replies: Receiver<String>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Worker {
    fn launch(session: &Session) -> Result<Self> {
        let mut cmd = Command::new(env::current_exe()?);
        cmd.arg("--session-worker")
            .arg("--players")
            .arg(session.players.to_string())
            .arg("--seed")
            .arg(session.seed.to_string())
            .env("RBX_SESSION_TIME", session.epoch.to_string());
        if let Some(p) = &session.place {
            cmd.arg("--project").arg(p);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let (tx, replies) = mpsc::sync_channel(1);
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            replies,
        })
    }
    fn send(&mut self, request: &Value, deadline: Instant) -> Result<Value> {
        ensure!(Instant::now() < deadline, "Simulation timed out");
        writeln!(self.input, "{request}")?;
        self.input.flush()?;
        let line = self
            .replies
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => anyhow::anyhow!("Simulation timed out"),
                mpsc::RecvTimeoutError::Disconnected => {
                    anyhow::anyhow!("Simulation worker exited unexpectedly")
                }
            })?;
        let mut reply: Value = serde_json::from_str(&line)?;
        if let Some(error) = reply["error"].as_str() {
            bail!("{error}")
        }
        ensure!(reply["result"].is_object(), "Invalid simulation reply");
        Ok(reply["result"].take())
    }
}

// Replay the committed input journal into a clean, pinned place. A failed replay
// never replaces a healthy worker. Snapshots share entries across branches.
type Journal = Vec<Arc<(Value, Value)>>;
pub struct Session {
    worker: Option<Worker>,
    _temp: tempfile::TempDir,
    place: Option<PathBuf>,
    players: u64,
    seed: u64,
    epoch: u64,
    timeout: Duration,
    journal: Journal,
    snapshots: HashMap<String, Journal>,
    errors: VecDeque<String>,
}

impl Session {
    pub fn new(args: &Args, input: &Value) -> Result<Self> {
        let temp = tempfile::tempdir()?;
        let mut place = prepare(args, temp.path())?;
        if let Some(path) = &place
            && path.parent() != Some(temp.path())
        {
            let dest = temp.path().join("session.rbxl");
            fs::copy(path, &dest)?;
            place = Some(dest);
        }
        Ok(Self {
            worker: None,
            _temp: temp,
            place,
            players: input["players"].as_u64().unwrap_or(1),
            seed: input["seed"].as_u64().unwrap_or(1),
            epoch: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
            timeout: Duration::from_secs(args.timeout),
            journal: vec![],
            snapshots: HashMap::new(),
            errors: VecDeque::new(),
        })
    }
    fn replay(&self, journal: &Journal, deadline: Instant) -> Result<Worker> {
        let mut worker = Worker::launch(self)?;
        for (i, entry) in journal.iter().enumerate() {
            let result = worker
                .send(&entry.0, deadline)
                .context("Replaying session")?;
            ensure!(
                result == entry.1,
                "Replay diverged at step {}. Use deterministic returns and logs.",
                i + 1
            );
        }
        Ok(worker)
    }
    pub fn call(&mut self, tool: &str, args: Value) -> Result<Value> {
        let result = self.apply(tool, args);
        if let Err(err) = &result {
            if self.errors.len() >= 32 {
                self.errors.pop_front();
            }
            self.errors.push_back(format!("{tool}: {err:#}"));
        }
        result
    }
    fn apply(&mut self, tool: &str, args: Value) -> Result<Value> {
        if tool == "get_errors" {
            return Ok(json!({"errors":self.errors}));
        }
        if tool == "snapshot_state" {
            let name = args["name"].as_str().unwrap();
            ensure!(
                !self.snapshots.contains_key(name),
                "Snapshot already exists"
            );
            ensure!(self.snapshots.len() < 16, "Snapshot limit reached (16)");
            self.snapshots.insert(name.into(), self.journal.clone());
            return Ok(json!({"snapshot":name,"steps":self.journal.len()}));
        }
        let _slot = supervisor::acquire()?;
        let deadline = Instant::now() + self.timeout;
        if tool == "restore_state" {
            let journal = self
                .snapshots
                .get(args["name"].as_str().unwrap())
                .context("Unknown snapshot")?;
            let restored = self.replay(journal, deadline)?;
            self.worker = Some(restored);
            self.journal = journal.clone();
            return Ok(json!({"restored":args["name"],"steps":self.journal.len()}));
        }
        ensure!(
            self.journal.len() < 1024,
            "Session reached 1024 actions. Start a new server."
        );
        let mut worker = match self.worker.take() {
            Some(worker) => worker,
            None => self.replay(&self.journal, deadline)?,
        };
        let request = json!({"tool":tool,"args":args});
        let result = worker.send(&request, deadline)?;
        self.worker = Some(worker);
        self.journal.push(Arc::new((request, result.clone())));
        Ok(result)
    }
}
