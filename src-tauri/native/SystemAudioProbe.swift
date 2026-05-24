import AVFoundation
import CoreMedia
import Foundation
import ScreenCaptureKit

@available(macOS 13.0, *)
final class SystemAudioProbe: NSObject, SCStreamOutput {
    private var audioBuffers = 0
    private var audioSamples = 0
    private var firstBufferAt: Date?

    func stream(
        _ stream: SCStream,
        didOutputSampleBuffer sampleBuffer: CMSampleBuffer,
        of outputType: SCStreamOutputType
    ) {
        guard outputType == .audio else {
            return
        }

        guard CMSampleBufferDataIsReady(sampleBuffer) else {
            return
        }

        audioBuffers += 1
        audioSamples += sampleBuffer.numSamples

        if firstBufferAt == nil {
            firstBufferAt = Date()
            print("system-audio:first-buffer samples=\(sampleBuffer.numSamples)")
        }
    }

    func report(durationSeconds: Int) {
        print(
            "system-audio:summary duration_seconds=\(durationSeconds) buffers=\(audioBuffers) samples=\(audioSamples)"
        )
    }
}

@available(macOS 13.0, *)
private func defaultDisplayFilter() async throws -> SCContentFilter {
    let content = try await SCShareableContent.excludingDesktopWindows(
        false,
        onScreenWindowsOnly: true
    )

    guard let display = content.displays.first else {
        throw ProbeError.noDisplay
    }

    return SCContentFilter(display: display, excludingWindows: [])
}

@available(macOS 13.0, *)
private func runProbe(durationSeconds: Int) async throws {
    let filter = try await defaultDisplayFilter()
    let configuration = SCStreamConfiguration()
    configuration.capturesAudio = true
    configuration.excludesCurrentProcessAudio = true
    configuration.minimumFrameInterval = CMTime(value: 1, timescale: 5)
    configuration.width = 2
    configuration.height = 2

    let probe = SystemAudioProbe()
    let stream = SCStream(filter: filter, configuration: configuration, delegate: nil)
    let queue = DispatchQueue(label: "app.acecue.system-audio-probe")

    try stream.addStreamOutput(probe, type: .audio, sampleHandlerQueue: queue)
    try await stream.startCapture()
    print("system-audio:started duration_seconds=\(durationSeconds)")

    try await Task.sleep(nanoseconds: UInt64(durationSeconds) * 1_000_000_000)

    try await stream.stopCapture()
    probe.report(durationSeconds: durationSeconds)
}

private enum ProbeError: Error, CustomStringConvertible {
    case noDisplay
    case unsupportedMacOS

    var description: String {
        switch self {
        case .noDisplay:
            return "no display is available for ScreenCaptureKit"
        case .unsupportedMacOS:
            return "ScreenCaptureKit audio capture requires macOS 13 or newer"
        }
    }
}

@main
struct Main {
    static func main() async {
        let durationSeconds = CommandLine.arguments
            .dropFirst()
            .first
            .flatMap(Int.init) ?? 5

        do {
            if #available(macOS 13.0, *) {
                try await runProbe(durationSeconds: durationSeconds)
            } else {
                throw ProbeError.unsupportedMacOS
            }
        } catch {
            fputs("system-audio:error \(error)\n", stderr)
            Foundation.exit(1)
        }
    }
}
