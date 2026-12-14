"""Read-only comparison against the private release branch. No install command."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess

REPO = "Intelfy-Co/rbx-headless"
SKILL = Path(__file__).resolve().parents[1]
PREFIX = "skills/rbx-headless/"


def read(*cmd):
    result = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True,
                            timeout=10, check=True, env=dict(os.environ, GH_PROMPT_DISABLED="1"))
    return result.stdout.decode("utf-8").strip()


def api(path, *args):
    return read("gh", "api", "--hostname", "github.com", f"repos/{REPO}/{path}", *args)


def semver(value):
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", value):
        raise ValueError("Unexpected version")
    return tuple(map(int, value.split(".")))


def blob(path):
    data = path.read_bytes().replace(b"\r\n", b"\n")
    return hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest()


def check():
    commit = api("commits/main", "--jq", ".sha")
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("Invalid revision")
    manifest = api(f"contents/Cargo.toml?ref={commit}", "-H", "Accept: application/vnd.github.raw+json")
    version = re.search(r'(?m)^version\s*=\s*"([^"]+)"', manifest)
    if not version:
        raise ValueError("Missing package version")
    latest = version.group(1)
    release = semver(latest)
    tree = json.loads(api(f"git/trees/{commit}?recursive=1"))
    if tree.get("truncated"):
        raise ValueError("Incomplete tree")
    files = {x["path"]: x["sha"] for x in tree["tree"]
             if x["type"] == "blob" and x["path"].startswith(PREFIX)}
    if PREFIX + "SKILL.md" not in files:
        raise ValueError("Missing remote skill")
    local = {PREFIX + f.relative_to(SKILL).as_posix(): blob(f) for f in SKILL.rglob("*")
             if f.is_file() and "__pycache__" not in f.parts and f.name != ".DS_Store"}
    binary = shutil.which("rbx-headless")
    installed = read(binary, "--version").removeprefix("rbx-headless ") if binary else None
    current = semver(installed) if installed else None
    if current and current > release:
        status = "local-newer"
    elif not current or current < release or local != files:
        status = "approval-required"
    else:
        status = "current"
    return dict(status=status, repo=REPO, revision=commit, installed=installed,
                latest=latest, skill_differs=local != files)


def report():
    try:
        return check()
    except (OSError, subprocess.SubprocessError, ValueError, KeyError, TypeError):
        return dict(status="unavailable", repo=REPO,
                    message="Update check failed. Check GitHub CLI access. Continue locally.")


if __name__ == "__main__":
    print(json.dumps(report()))
