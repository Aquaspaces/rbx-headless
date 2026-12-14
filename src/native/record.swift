// macOS 15+. Never use a display, another PID or the foreground window as a fallback.
import AppKit
import AVFoundation
import ScreenCaptureKit

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(1)
}
let args = CommandLine.arguments
guard CGPreflightScreenCaptureAccess() else {
    fail("Allow Screen & System Audio Recording for the calling terminal or agent in macOS Settings, then restart it.")
}
if args.count == 2 && args[1] == "check" { exit(0) }
guard args.count == 7, let pid = Int32(args[1]), let seconds = Int(args[2]),
      let delay = Int(args[3]), let fps = Int32(args[4]) else { fail("Invalid recorder arguments") }
let timeout = Double(args[5]) ?? 15
let destination = URL(fileURLWithPath: args[6])
let app = NSApplication.shared
app.setActivationPolicy(.accessory)

// Use an in-memory calibration frame to find the game view, including with
// docked panels or different display scales. Nothing is saved during calibration.
func detect(_ image: CGImage) -> CGRect? {
    let w = image.width, h = image.height
    guard let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8,
        bytesPerRow: w*4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
        let pixels = ctx.data?.assumingMemoryBound(to: UInt8.self) else {return nil}
    ctx.draw(image, in: CGRect(x:0, y:0, width:w, height:h))
    var cols = [Int](repeating:0, count:w), rows = [Int](repeating:0, count:h)
    for y in 0..<h {
        for x in 0..<w {
            let i = (y*w+x)*4
            if pixels[i]>215 && pixels[i+1]<45 && pixels[i+2]>190 {
                cols[x]+=1
                rows[y]+=1
            }
        }
    }
    guard let a = cols.max(), let b = rows.max(), a >= 120, b >= 200,
          let x = cols.firstIndex(where: {$0 > a/2}), let y = rows.firstIndex(where: {$0 > b/2}),
          let right = cols.lastIndex(where: {$0 > a/2}), let bottom = rows.lastIndex(where: {$0 > b/2}),
          (right-x)*3 < b*4, (bottom-y)*3 < a*4 else { return nil }
    return CGRect(x:x, y:y, width:(right+1-x)/2*2, height:(bottom+1-y)/2*2)
}
final class Delegate: NSObject, SCRecordingOutputDelegate, SCStreamDelegate {
    var stream: SCStream?
    var stopping = false
    var duration = 0.0
    func recordingOutputDidStartRecording(_ output: SCRecordingOutput) {
        DispatchQueue.main.asyncAfter(deadline:.now()+self.duration) {
            self.stopping = true
            Task { @MainActor in
                do { try await self.stream?.stopCapture() }
                catch { fail("Could not stop capture: \(error)") }
            }
        }
    }
    func recordingOutputDidFinishRecording(_ output: SCRecordingOutput) {
        guard stopping else {fail("Studio stopped rendering before the clip finished")}
        exit(0)
    }
    func recordingOutput(_ output: SCRecordingOutput, didFailWithError error: Error) {
        fail("Recording failed: \(error)")
    }
    func stream(_ stream: SCStream, didStopWithError error: Error) {
        fail("Studio window unavailable: \(error)")
    }
}
let delegate = Delegate()
// Allow for encoder startup. FFmpeg trims the result to the requested duration.
delegate.duration = Double(seconds) + 0.75
Task { @MainActor in
    do {
        let deadline = Date().addingTimeInterval(timeout)
        var calibrated: (SCContentFilter, SCStreamConfiguration, CGRect)?
        var last = "waiting for the Play window"
        var marker: (CGWindowID, CGRect)?
        while Date() < deadline {
            try await Task.sleep(nanoseconds:120_000_000)
            let content = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly:false)
            let matches = content.windows.filter { w in
                w.owningApplication?.processID == pid &&
                w.owningApplication?.bundleIdentifier == "com.Roblox.RobloxStudio" &&
                w.windowLayer == 0 && w.frame.width > 400 && w.frame.height > 300
            }
            guard let win = matches.max(by: { $0.frame.width*$0.frame.height < $1.frame.width*$1.frame.height }) else {continue}
            let filter = SCContentFilter(desktopIndependentWindow:win)
            let cfg = SCStreamConfiguration()
            cfg.showsCursor = false
            cfg.capturesAudio = false
            cfg.ignoreShadowsSingleWindow = true
            let scale = min(CGFloat(filter.pointPixelScale), 3840/win.frame.width, 2160/win.frame.height)
            cfg.width = Int(win.frame.width*scale/2)*2
            cfg.height = Int(win.frame.height*scale/2)*2
            cfg.minimumFrameInterval = CMTime(value:1,timescale:fps)
            do {
                let image = try await SCScreenshotManager.captureImage(contentFilter:filter, configuration:cfg)
                last = "waiting for the client marker (window \(win.windowID), \(image.width)x\(image.height))"
                if let r = detect(image) {
                    marker = (win.windowID,r)
                } else if let (id,rect) = marker, id == win.windowID {
                    calibrated = (filter,cfg,rect)
                    break
                }
            } catch {last = error.localizedDescription}
        }
        guard let (filter,cfg,rect) = calibrated else {
            fail("Could not isolate Play viewport: \(last). Keep the desktop unlocked, check Studio sign-in or increase --timeout.")
        }
        try await Task.sleep(nanoseconds:UInt64(delay)*1_000_000_000)
        print("crop=\(Int(rect.width)):\(Int(rect.height)):\(Int(rect.minX)):\(Int(rect.minY))")
        fflush(stdout)
        let stream = SCStream(filter:filter, configuration:cfg, delegate:delegate)
        let rc = SCRecordingOutputConfiguration()
        rc.outputURL = destination
        rc.outputFileType = .mov
        rc.videoCodecType = .h264
        let output = SCRecordingOutput(configuration:rc,delegate:delegate)
        try stream.addRecordingOutput(output)
        delegate.stream = stream
        try await stream.startCapture()
    } catch {fail("ScreenCaptureKit: \(error)")}
}
app.run()
