// The demo video's encoder, with macOS's own AVFoundation (no ffmpeg). Run by `--example demo_video`:
//   swift make_video.swift frames W H FPS out.mov   raw BGRA frames on stdin → H.264
//   swift make_video.swift mux video.mov audio.wav out.mp4   the two together, the sound as AAC
import AVFoundation
import Foundation
import ImageIO

let a = CommandLine.arguments
func die(_ s: String) -> Never { FileHandle.standardError.write((s + "\n").data(using: .utf8)!); exit(1) }

if a.count == 6 && a[1] == "frames" {
    let (w, h, fps) = (Int(a[2])!, Int(a[3])!, Int32(a[4])!)
    let url = URL(fileURLWithPath: a[5])
    try? FileManager.default.removeItem(at: url)
    let writer = try! AVAssetWriter(outputURL: url, fileType: .mov)
    let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
        AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: w, AVVideoHeightKey: h,
        AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: 3_000_000, AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel]])
    input.expectsMediaDataInRealTime = false
    let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA, kCVPixelBufferWidthKey as String: w, kCVPixelBufferHeightKey as String: h])
    writer.add(input)
    writer.startWriting()
    writer.startSession(atSourceTime: .zero)
    let size = w * h * 4
    let stdin = FileHandle.standardInput
    var n: Int64 = 0
    while true {
        var frame = Data()
        while frame.count < size {
            let d = stdin.readData(ofLength: size - frame.count)
            if d.isEmpty { break }
            frame.append(d)
        }
        if frame.count < size { break }
        while !input.isReadyForMoreMediaData { usleep(1000) }
        var pb: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, adaptor.pixelBufferPool!, &pb)
        guard let buf = pb else { die("no pixel buffer") }
        CVPixelBufferLockBaseAddress(buf, [])
        let dst = CVPixelBufferGetBaseAddress(buf)!
        let row = CVPixelBufferGetBytesPerRow(buf)
        frame.withUnsafeBytes { src in
            for y in 0..<h { memcpy(dst + y * row, src.baseAddress! + y * w * 4, w * 4) }
        }
        CVPixelBufferUnlockBaseAddress(buf, [])
        adaptor.append(buf, withPresentationTime: CMTime(value: n, timescale: fps))
        n += 1
    }
    input.markAsFinished()
    let done = DispatchSemaphore(value: 0)
    writer.finishWriting { done.signal() }
    done.wait()
    if writer.status != .completed { die("video: \(String(describing: writer.error))") }
} else if a.count == 5 && a[1] == "mux" {
    let video = AVURLAsset(url: URL(fileURLWithPath: a[2]))
    // the WAV as AAC first (an MP4 takes no PCM), so the video then goes through untouched
    let m4a = URL(fileURLWithPath: a[3] + ".m4a")
    try? FileManager.default.removeItem(at: m4a)
    let ax = AVAssetExportSession(asset: AVURLAsset(url: URL(fileURLWithPath: a[3])), presetName: AVAssetExportPresetAppleM4A)!
    ax.outputURL = m4a; ax.outputFileType = .m4a
    let ad = DispatchSemaphore(value: 0)
    ax.exportAsynchronously { ad.signal() }
    ad.wait()
    if ax.status != .completed { die("audio: \(String(describing: ax.error))") }
    let audio = AVURLAsset(url: m4a)
    let out = URL(fileURLWithPath: a[4])
    try? FileManager.default.removeItem(at: out)
    let comp = AVMutableComposition()
    let vt = video.tracks(withMediaType: .video)[0]
    let range = CMTimeRange(start: .zero, duration: video.duration)
    try! comp.addMutableTrack(withMediaType: .video, preferredTrackID: kCMPersistentTrackID_Invalid)!.insertTimeRange(range, of: vt, at: .zero)
    let at = audio.tracks(withMediaType: .audio)[0]
    let arange = CMTimeRange(start: .zero, duration: CMTimeMinimum(audio.duration, video.duration))
    try! comp.addMutableTrack(withMediaType: .audio, preferredTrackID: kCMPersistentTrackID_Invalid)!.insertTimeRange(arange, of: at, at: .zero)
    guard let ex = AVAssetExportSession(asset: comp, presetName: AVAssetExportPresetPassthrough) else { die("no export") }
    let session = ex
    session.outputURL = out
    session.outputFileType = .mp4
    let done = DispatchSemaphore(value: 0)
    session.exportAsynchronously { done.signal() }
    done.wait()
    if session.status != .completed { die("mux: \(String(describing: session.error))") }
} else if a.count == 6 && a[1] == "gif" {
    // raw BGRA frames on stdin → an animated GIF that loops (the README's clip: GitHub shows it in the page)
    let (w, h, fps) = (Int(a[2])!, Int(a[3])!, Double(a[4])!)
    let url = URL(fileURLWithPath: a[5]) as CFURL
    var frames: [CGImage] = []
    let size = w * h * 4
    while true {
        var frame = Data()
        while frame.count < size { let d = FileHandle.standardInput.readData(ofLength: size - frame.count); if d.isEmpty { break }; frame.append(d) }
        if frame.count < size { break }
        let provider = CGDataProvider(data: frame as CFData)!
        let info = CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
        frames.append(CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: w * 4, space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: info, provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)!)
    }
    guard let dest = CGImageDestinationCreateWithURL(url, "com.compuserve.gif" as CFString, frames.count, nil) else { die("no gif") }
    CGImageDestinationSetProperties(dest, [kCGImagePropertyGIFDictionary as String: [kCGImagePropertyGIFLoopCount as String: 0]] as CFDictionary)
    let props = [kCGImagePropertyGIFDictionary as String: [kCGImagePropertyGIFDelayTime as String: 1.0 / fps]] as CFDictionary
    for f in frames { CGImageDestinationAddImage(dest, f, props) }
    if !CGImageDestinationFinalize(dest) { die("gif: not written") }
} else {
    die("usage: frames W H FPS out.mov | mux video.mov audio.wav out.mp4 | gif W H FPS out.gif")
}
