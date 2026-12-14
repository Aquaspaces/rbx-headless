# Record a Studio playtest

Use native mode to see the actual game's lighting, UI, animation and physics. The command starts Roblox Studio, runs the local place in Play mode and saves a silent H.264 video of the game viewport. Regular Luau tests never launch Studio.

## Requirements

- An unlocked graphical desktop with Roblox Studio installed and signed in. Open Studio once to finish any updates.
- FFmpeg with libx264 available on PATH. Rojo is needed only for project files.
- On macOS 15 or later, install Xcode Command Line Tools. Allow Screen Recording for the calling terminal or agent in System Settings, then restart that app. The recorder uses Apple's [ScreenCaptureKit](https://developer.apple.com/documentation/screencapturekit).
- On Windows 10 version 1903 or later, including Windows 11, use a desktop with Direct3D 11 and [Windows Graphics Capture](https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/screen-capture) enabled. The recorder runs in the Rust process. Windows may display a capture border or focus the Studio window. A headless CI service cannot run the Studio recording test.

## Make a clip

From the repository root, try the included project. It moves a block in front of a scripted camera.

```sh
rbx-headless native -p examples/native/default.project.json --seconds 5 --timeout 60 -o demo.mp4
```

To record your own scene, use a trusted project or an existing place. The game's own scripts control the action and camera. Set up an automated local scenario lasting at least as long as the calibration, delay and recording combined.

```sh
rbx-headless native -p my-game.rbxl --delay 2 --seconds 15 --fps 30 --timeout 60 -o playtest.mp4
```

The same command works in PowerShell and macOS shells. Use a fresh output filename on a local filesystem that supports hard links. The parent folder must exist. If detection fails, pass `--studio` with the full executable path. Windows searches the local Roblox Versions folders for RobloxStudioBeta.exe. On macOS the default is `/Applications/RobloxStudio.app/Contents/MacOS/RobloxStudio`.

## What to expect

1. The runner builds or copies the place to a temporary directory and starts a new [Studio command-line session](https://create.roblox.com/docs/studio/cli). On macOS it requests background launch. A Studio window still exists. Use another desktop or machine to avoid a visible window entirely.
2. An in-memory LocalScript covers the viewport with a pink rectangle for about three seconds so the recorder can locate the gameplay area. Game time continues. The recorder waits for the rectangle to disappear, then waits the requested delay. Allow enough startup time with `--timeout`. Keep the desktop unlocked and the window open, at a fixed size, and avoid switching tabs.
3. Only the launched Studio process's window is eligible. The macOS helper temporarily records that window as a MOV and crops the final MP4. Windows sends the window frames to FFmpeg for cropping and encoding. Studio UI that overlaps the viewport and in-game identifiers can appear. Review before sharing.
4. The runner ends the temporary Studio process after capture. It does not edit the source place or install a Studio plugin. Code in your game still runs with its usual Studio permissions. Use test data and disable production side effects. An interrupted process may require manual cleanup.

`--seconds` accepts 1–600 wall seconds. `--delay` accepts 0–600. `--fps` is a target from 1 to 60. Effective frame rate depends on the desktop and Studio. The encoder can repeat frames when Studio renders slowly. On macOS allow up to one extra second for capture before the clip is trimmed. If calibration fails, check Studio login, permissions, timeouts, plugin conflicts and whether a LocalScript removes the marker. The command never falls back to recording the whole screen.

A successful command verifies recording only. For game assertions run your test harness separately. Headless scene files store simplified geometry and cannot restore an arbitrary Studio session. To film an existing match, use a place that plays that game's own replay format.

## Verify a desktop installation

From a checkout on Windows or macOS with the prerequisites above and `ffprobe` on PATH, run the opt-in test below. It opens Studio, records the demo to a temporary directory and checks for one H.264 video stream with 150 frames in five seconds. Normal test runs skip it.

```sh
cargo test --locked --release --test native records_demo_viewport -- --ignored
```
