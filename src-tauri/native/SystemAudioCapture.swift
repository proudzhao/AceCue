import AVFoundation
import CoreMedia
import Foundation
import ScreenCaptureKit

/// SystemAudioCapture — captures system audio via ScreenCaptureKit and writes
/// 16kHz mono i16 PCM to stdout.
///
/// Lifecycle:
///   1. Rust spawns this helper.
///   2. Helper starts SCStream capture immediately.
///   3. PCM data flows to stdout continuously.
///   4. Rust kills the process to stop capture.
///
/// Requires macOS 13+.

// MARK: - Globals

private let outputFormat = AVAudioFormat(
    commonFormat: .pcmFormatInt16,
    sampleRate: 16_000,
    channels: 1,
    interleaved: true
)!

private var converter: AVAudioConverter?
private var cachedInputFormat: AVAudioFormat?
private var firstCallback = true

private func debugStderr(_ message: String) {
    if let data = "\(message)\n".data(using: .utf8) {
        try? FileHandle.standardError.write(contentsOf: data)
    }
}

// MARK: - Audio Conversion

private func convertAudioBuffer(_ sampleBuffer: CMSampleBuffer) -> Data? {
    guard let formatDesc = CMSampleBufferGetFormatDescription(sampleBuffer),
          var asbd = CMAudioFormatDescriptionGetStreamBasicDescription(formatDesc)?.pointee else {
        return nil
    }

    guard let inputFmt = AVAudioFormat(streamDescription: &asbd) else { return nil }

    if firstCallback {
        firstCallback = false
        debugStderr("{\"status\":\"first_buffer\",\"sample_rate\":\(inputFmt.sampleRate),\"channels\":\(inputFmt.channelCount),\"interleaved\":\(inputFmt.isInterleaved)}")
    }

    if converter == nil || cachedInputFormat != inputFmt {
        converter = AVAudioConverter(from: inputFmt, to: outputFormat)
        cachedInputFormat = inputFmt
    }

    guard let conv = converter else { return nil }

    let frameCount = AVAudioFrameCount(sampleBuffer.numSamples)

    // Extract audio buffer list from CMSampleBuffer
    var bufferListSize = 0
    var status = CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer(
        sampleBuffer,
        bufferListSizeNeededOut: &bufferListSize,
        bufferListOut: nil,
        bufferListSize: 0,
        blockBufferAllocator: kCFAllocatorDefault,
        blockBufferMemoryAllocator: kCFAllocatorDefault,
        flags: 0,
        blockBufferOut: nil
    )
    guard status == noErr, bufferListSize > 0 else { return nil }

    let ablRaw = UnsafeMutableRawPointer.allocate(byteCount: bufferListSize, alignment: 16)
    defer { ablRaw.deallocate() }

    var blockBuffer: CMBlockBuffer?
    status = CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer(
        sampleBuffer,
        bufferListSizeNeededOut: nil,
        bufferListOut: ablRaw.assumingMemoryBound(to: AudioBufferList.self),
        bufferListSize: bufferListSize,
        blockBufferAllocator: kCFAllocatorDefault,
        blockBufferMemoryAllocator: kCFAllocatorDefault,
        flags: 0,
        blockBufferOut: &blockBuffer
    )
    guard status == noErr else { return nil }

    guard let inputBuf = AVAudioPCMBuffer(pcmFormat: inputFmt, frameCapacity: frameCount) else {
        return nil
    }
    inputBuf.frameLength = frameCount

    let srcAbl = UnsafeMutableAudioBufferListPointer(
        ablRaw.assumingMemoryBound(to: AudioBufferList.self)
    )
    let dstAbl = UnsafeMutableAudioBufferListPointer(inputBuf.mutableAudioBufferList)

    if inputFmt.isInterleaved {
        guard let src = srcAbl.first, let dst = dstAbl.first,
              let srcData = src.mData, let dstData = dst.mData else { return nil }
        memcpy(dstData, srcData, min(Int(src.mDataByteSize), Int(dst.mDataByteSize)))
    } else {
        for (index, src) in srcAbl.enumerated() {
            guard index < dstAbl.count,
                  let srcData = src.mData,
                  let dstData = dstAbl[index].mData else { break }
            memcpy(dstData, srcData, min(Int(src.mDataByteSize), Int(dstAbl[index].mDataByteSize)))
        }
    }

    // Convert to 16kHz mono i16
    let ratio = outputFormat.sampleRate / inputFmt.sampleRate
    let outputFrameCapacity = AVAudioFrameCount(Double(frameCount) * ratio + 1.0)
    guard let outputBuf = AVAudioPCMBuffer(
        pcmFormat: outputFormat,
        frameCapacity: outputFrameCapacity
    ) else { return nil }

    var conversionError: NSError?
    let inputBlock: AVAudioConverterInputBlock = { _, outStatus in
        outStatus.pointee = .haveData
        return inputBuf
    }

    conv.convert(to: outputBuf, error: &conversionError, withInputFrom: inputBlock)

    if let error = conversionError {
        debugStderr("{\"warning\":\"conversion_error\",\"detail\":\"\(error.localizedDescription)\"}")
        return nil
    }

    guard outputBuf.frameLength > 0,
          let channelData = outputBuf.int16ChannelData else { return nil }

    let sampleCount = Int(outputBuf.frameLength)
    let byteCount = sampleCount * MemoryLayout<Int16>.stride
    let rawPointer = UnsafeRawPointer(channelData.pointee)
    return Data(bytes: rawPointer, count: byteCount)
}

// MARK: - SCStreamOutput Handler

@available(macOS 13.0, *)
private final class CaptureHandler: NSObject, SCStreamOutput {
    func stream(
        _ stream: SCStream,
        didOutputSampleBuffer sampleBuffer: CMSampleBuffer,
        of outputType: SCStreamOutputType
    ) {
        guard outputType == .audio else { return }
        guard CMSampleBufferDataIsReady(sampleBuffer) else { return }

        if let pcm = convertAudioBuffer(sampleBuffer) {
            do {
                try FileHandle.standardOutput.write(contentsOf: pcm)
            } catch {
                // Pipe broken — Rust killed us
                Foundation.exit(0)
            }
        }
    }
}

// MARK: - Entry Point

@main
struct Main {
    static func main() async {
        guard #available(macOS 13.0, *) else {
            debugStderr("{\"error\":\"unsupported_macos\"}")
            Foundation.exit(1)
        }

        debugStderr("{\"status\":\"ready\"}")

        let content: SCShareableContent
        do {
            content = try await SCShareableContent.excludingDesktopWindows(
                false,
                onScreenWindowsOnly: true
            )
        } catch {
            debugStderr("{\"error\":\"shareable_content_failed\",\"detail\":\"\(error.localizedDescription)\"}")
            Foundation.exit(1)
        }

        guard let display = content.displays.first else {
            debugStderr("{\"error\":\"no_display\"}")
            Foundation.exit(1)
        }

        let filter = SCContentFilter(display: display, excludingWindows: [])
        let config = SCStreamConfiguration()
        config.capturesAudio = true
        config.excludesCurrentProcessAudio = true
        config.minimumFrameInterval = CMTime(value: 1, timescale: 10)
        config.width = 2
        config.height = 2
        config.queueDepth = 8

        let handler = CaptureHandler()
        let stream = SCStream(filter: filter, configuration: config, delegate: nil)
        let queue = DispatchQueue(label: "app.acecue.system-audio-capture")

        do {
            try stream.addStreamOutput(handler, type: .audio, sampleHandlerQueue: queue)
            try await stream.startCapture()
        } catch {
            debugStderr("{\"error\":\"start_capture_failed\",\"detail\":\"\(error.localizedDescription)\"}")
            Foundation.exit(1)
        }

        debugStderr("{\"status\":\"capturing\"}")

        // Park the main thread — Rust kills us when done.
        let semaphore = DispatchSemaphore(value: 0)
        semaphore.wait()
    }
}
