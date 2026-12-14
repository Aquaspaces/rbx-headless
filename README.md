![rbx-headless by Intelfy](docs/banner.svg)

[![CI](https://github.com/Intelfy-Co/rbx-headless/actions/workflows/ci.yml/badge.svg)](https://github.com/Intelfy-Co/rbx-headless/actions/workflows/ci.yml)
[![License MIT](https://img.shields.io/badge/license-MIT-216d5c)](LICENSE)
[![Version](https://img.shields.io/badge/version-0.2.0-42556d)](CHANGELOG.md)

**Run Roblox Luau tests from your terminal without opening Studio.** Test a purchase from 100 simulated clients, force a save to fail, or let a coding agent inspect a running session. Each test gets a fresh process, Luau VM, and in-memory DataStore.

[Quick start](#quick-start) · [CLI and Luau API](docs/guide.md) · [MCP setup](docs/mcp.md) · [Benchmarks](benchmarks/README.md) · [Contributing](CONTRIBUTING.md)

## Quick start

Install [stable Rust](https://rustup.rs/) and a C++ toolchain. On macOS use Xcode Command Line Tools, on Ubuntu use `build-essential`, and on Windows use Visual Studio Build Tools with the C++ workload.

```sh
cargo install --locked --git https://github.com/Intelfy-Co/rbx-headless.git --tag v0.2.0
rbx-headless --version
rbx-headless --empty --clients 4 -e "assert(#game.Players:GetPlayers() == 4)"
```

A successful smoke test ends with `1/1 passed`. The binary embeds Luau and the [Lune Roblox data model](https://github.com/lune-org/lune). No Roblox login or Studio installation is required.

### Run the examples

```sh
git clone https://github.com/Intelfy-Co/rbx-headless.git
cd rbx-headless
rbx-headless --empty --clients 100 examples/multiplayer.test.luau
rbx-headless --empty examples/datastore.test.luau
```

The [multiplayer test](examples/multiplayer.test.luau) checks that each player receives a private inventory update and a shared broadcast. The [save test](examples/datastore.test.luau) verifies that a balance survives an outage, failed updates, and throttling. A virtual clock lets a minute of retry logic run without a minute of waiting.

### Load a Rojo project

Install [Rojo](https://github.com/rojo-rbx/rojo/releases) on your PATH for project builds. The included [shop](examples/shop) has a shared catalog, server script, and checkout test.

```sh
rbx-headless -p examples/shop/default.project.json --check
rbx-headless -p examples/shop/default.project.json --clients 4 examples/shop/checkout.test.luau
```

Each customer starts with 10 coins, buys an apple for 4, then tries to buy an 8-coin melon. The test fails if the second purchase succeeds or changes the balance.

## Add a test to your game

Save this as `tests/headless/save.test.luau` in your game checkout.

```luau
local store = game:GetService("DataStoreService"):GetDataStore("Profiles")
store:SetAsync("player-1", { coins = 10 })
headless.datastore.failNext("SetAsync")

local saved = pcall(function()
    store:SetAsync("player-1", { coins = 0 })
end)

assert(not saved, "the simulated failure never happened")
assert(store:GetAsync("player-1").coins == 10, "failed write changed the save")
```

From the game directory, run the suite or repeat it with different seeds.

```sh
rbx-headless
rbx-headless --jobs 8 --repeat 16 --seed 42 --json
```

The CLI builds `default.project.json` once per invocation if present. Pass `-p path/to/game.rbxl` or `-p path/to/game.rbxlx` to reuse a local place, or `--empty` to skip the build. A failing test exits with code 1. [See discovery rules, timeouts, and JSON reports](docs/guide.md).

## For coding agents

Run `rbx-headless mcp --empty` through an MCP client, or replace `--empty` with `--project /absolute/path/to/default.project.json`. The local stdio server exposes 13 tools. An agent can join players, run Luau as one client, simulate a remote call, then restore a snapshot and try a different outcome. [Configure an agent and try a session](docs/mcp.md).

## Performance

In [five paired launches](benchmarks/README.md) on an Apple M4 Pro, the same 42 logic checks returned a passing result in a median **34 ms** with rbx-headless and **2.80 s** with Studio. The advantage comes from avoiding editor startup. In an already loaded session, Studio ran each pass faster.

## What the simulator covers

| Use rbx-headless for | Verify in the Roblox engine |
| --- | --- |
| Module logic, server rules, save retries | Live service quotas, real purchases and persistence |
| Player joins, remote calls, client-specific state | Full replication, streaming and network timing |
| Scheduled tasks and simulated Heartbeat | Physics, terrain, rendering and device input |

Scripts start explicitly. Clients share a virtual clock and run cooperatively inside a test worker. Separate workers run in parallel. Test projects and agent commands must be trusted. [Read the runtime limits](docs/guide.md#runtime-behavior).

## License

[MIT](LICENSE) © Intelfy. This independent project is unaffiliated with Roblox Corporation. Third-party components retain their respective licenses.
