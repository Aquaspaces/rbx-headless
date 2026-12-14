# rbx-headless 0.2.0 and Roblox Studio

The median wait for the last passing check fell from 2.80 seconds to 33.7 milliseconds when launching a fresh process for each suite. That saved 2.76 seconds per run. When both environments were already loaded, Studio ran this suite faster.

| Measurement | Roblox Studio | rbx-headless 0.2.0 |
| --- | ---: | ---: |
| Launch to final pass message | 2,796 ms | 33.7 ms |
| Launch to process exit | 4,415 ms | 34.0 ms |
| Sampled peak resident memory | 2,932 MiB | 33.2 MiB |
| Per suite after warm-up | 8.7 ms | 17.1 ms |

The comparison used an Apple M4 Pro with 48 GiB RAM, macOS 26.6.2 and Studio 0.750.0.7502041. Both programs passed the same 42 game logic checks for movement modifiers, invites and save serialization. The tests cover a private project. The included shop example exercises a different workload. The input hashes are included with the measurements. These tests exclude the build, Play mode, rendering, physics and multiplayer replication.

- **Fresh launches.** Five paired trials alternated launch order. Each used a new process with OS caches intact. Studio ran the local place using its background RunScript task in edit mode. The external timer recorded when the final pass message became visible on stdout and when the process exited. Output buffering and shutdown time affect these measurements.
- **Memory.** A separate run per tool sampled resident memory via macOS proc_pidinfo. The runner measurement sums the CLI and its worker at each sample. The Studio measurement covers the main Studio process. Requested sampling intervals were 0.5 ms for the runner and 4 ms for Studio. Sampled RSS can miss brief peaks and includes shared pages. It is an estimate for this workload.
- **Warm sessions.** Each tool loaded the suite once and then ran three batches of 50 passes with per-check prints suppressed. Studio used its internal elapsed clock because its output arrived in bursts. The persistent MCP session used wall time for one request per batch because the runner exposes a virtual Luau clock. Medians include different measurement overheads.
- **Parallelism.** Across three trials, 64 independent copies of the same suite took 1,764 ms with one runner worker and 274 ms with eight, a 6.4× throughput increase. The Studio baseline was sequential.

[Measured timings and input hashes](v0.2.0.json)

## Measure your own suite

Use a trusted local place and a standalone script that runs in both environments. Put a unique pass message after the last assertion. For a fresh-launch comparison on macOS, run these commands separately with absolute paths in the variables. The first command opens a background Studio instance and closes it when the script finishes.

```sh
/Applications/RobloxStudio.app/Contents/MacOS/RobloxStudio --background --task RunScript --localPlaceFile "$PLACE" --runScriptFile "$SUITE" --quitAfterExecution
rbx-headless -p "$PLACE" "$SUITE"
```

Measure from process start to the passing message and to process exit separately. Alternate the launch order, validate every result, and compare medians. For a parallel throughput test, use the same input with `--repeat 64 --jobs 1` and `--repeat 64 --jobs 8`.
