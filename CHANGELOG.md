# Changelog

## 0.6.1 · Navigation

- Track different floors in the same grid cell so agents can return over a bridge.
- Project airborne endpoints onto nearby ground and check capsule clearance on ramps and stairs.
- Check support between waypoints, mark short jumps and reject blocked vertical transitions. Keep a clear line to nearby targets at walls.
- Exercise actual movement in [a jump test](examples/jump.test.luau). See [navigation limits](docs/simulation.md) for differences from Studio.

## 0.6.0 · Play a local game

- Open a saved place or project folder with --play, join players after server startup and start client scripts. Support one-call Play sessions over MCP.
- Report simulated activity, warnings, missing assets, unresolved WaitForChild calls and compatibility limits. Add --strict, --assets and --heap-mib.
- Add local model loading, camera and input helpers, query groups, terrain edits, contact events and indexed tags. See [Play](docs/play.md) for the supported subset.
- Keep existing test commands, explicit recording and the release skill's update approval step.

## 0.5.0 · Headless server simulation

- Boot enabled server scripts, report simulation counters and optionally fail on warnings.
- Add local world queries, character movement, bounded pathfinding, PCG random streams, player spawning and HTTP fixtures.
- Expose start_scripts and simulation_status to MCP agents. Support standalone Luau specs with --plain.
- Document [supported APIs and limits](docs/simulation.md). Random streams differ from 0.4.0.

## 0.4.0 · Native Studio recording

- Record a local Play viewport on macOS with ScreenCaptureKit or on Windows with Windows Graphics Capture.
- Include the agent skill and a read-only update check. Agents ask before installing a revision.
- Keep recording off by default. Native mode is a separate command from the simulator.

## 0.3.0 · Optional scene capture

- Record server geometry for later playback or render an MP4 while tests run. Both start off.
- Switch capture modes per session with the new MCP tool and agent skill.
- Add a conveyor example and tests for capture isolation, failure handling and video equivalence.

## 0.2.0 · Initial release

- Run Luau assertions from files, directories or inline snippets. Load a Rojo project or a prebuilt place.
- Run isolated workers in parallel with seeds, timeouts, virtual time and JSON results.
- Test simulated players with per-client module caches, remote events and remote functions.
- Exercise DataStore outages, failed operations, latency and throttling in memory.
- Control persistent sessions over MCP stdio with 13 tools, including snapshot replay and recovery after failed commands.

See [runtime limits](docs/guide.md#runtime-behavior) before choosing which tests to run locally.
