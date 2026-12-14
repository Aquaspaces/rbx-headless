# Test replays and offscreen video

Capture is **off by default**. Normal runs do not scan the scene, create recording directories or start FFmpeg. You can add `--capture off` explicitly. Each test and each repeat chooses one mode and gets its own output folder.

For actual Roblox visuals, use the separate [native Studio recorder](native.md) on macOS or Windows.

## Try the example

Run these commands from the repository root. The conveyor test moves a parcel through a gate and checks that the sensor counted it once.

```sh
rbx-headless --empty examples/conveyor.test.luau
rbx-headless --empty --capture replay examples/conveyor.test.luau
rbx-headless --empty --capture render examples/conveyor.test.luau
```

**Replay** writes a scene recording to `replay.jsonl`. This requires no video encoder. To make a movie later, pass the printed path to the replay command. The original test, place and Studio are unnecessary.

```sh
rbx-headless replay .rbx-headless/run-EXAMPLE/replay.jsonl -o conveyor.mp4
rbx-headless replay .rbx-headless/run-EXAMPLE/replay.jsonl --yaw -40 -o side.mp4
```

**Render** draws the scene in software as the test runs and pipes RGB frames to FFmpeg. The result is a silent 1280 × 720 H.264 MP4. It writes no separate replay. Both video paths need `ffmpeg` with the libx264 encoder on PATH. On macOS, `brew install ffmpeg` is one way to install it. Offline export refuses to overwrite files.

## Timing and outputs

- Use `--capture-dir clips` to change the output root from `.rbx-headless`. The runner allocates a unique directory per worker run. Keep the directory out of source control. Replays can reveal private object names and layout.
- The CLI prints the completed path. In `--json` mode read `results[i].capture.path` and `results[i].capture.mode`. A normal assertion failure still saves the last pose. Timeouts and encoder errors can leave no recording. A requested capture that fails makes that worker fail.
- Use `--fps 30` to sample 30 times per **virtual** second. The range is 1–60. The scheduler samples the current state before advancing time. It adds one final frame on completion, so a four-second test at 30 fps gives 121 frames. A zero-duration test has one frame. Use `task.wait()` or `--duration` to let scheduled work progress.
- Rendering counts toward the default 15-second worker timeout. Use `--timeout 120` for longer clips, or capture a replay and render later. Start with one worker for large scenes. Limits per recording are 36,000 frames, 10,000 visible parts and 512 MiB of replay data with at most 16 MiB per record.
- The first JSON line gives the format, frame rate and seed. Each subsequent line contains a scene and the number of frames to hold it. Scenes include virtual time, player and message counts, DataStore counters, camera settings and visible parts with local IDs, names, shapes, transforms, dimensions, opacity and color. A scene recording cannot restore executable state. Use MCP snapshots for that.

## Frame the scene

The orthographic camera fits the first nonempty scene and holds that framing. In a test you can set the center, vertical span in studs and angles in degrees. Update these fields as the test runs to move the camera.

```luau
headless.camera = {
    center = Vector3.new(0, 2, 0),
    height = 15,
    yaw = 30,
    pitch = 25,
}
```

The renderer draws blocks, wedges, cylinders and balls with directional shading and approximate transparency. It uses boxes for meshes and other unsupported shapes. Set a part's CFrame to move and rotate it. If you set Position separately, it takes precedence over CFrame translation in the recording.

Only the server Workspace contributes geometry. The simulator does not generate avatars for connected players. A script has to create their visible parts. Logic tests with no parts show a blank background. Terrain, textures, UI, client-only effects, Studio lighting and physics are outside this renderer.

See [MCP capture](mcp.md#record-a-session) to change mode mid-session. The [agent skill](../skills/rbx-headless/SKILL.md) uses these same controls.
