# Changelog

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
