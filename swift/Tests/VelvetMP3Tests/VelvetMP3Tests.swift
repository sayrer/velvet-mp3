import AVFoundation
import VelvetMP3
import XCTest

final class VelvetMP3Tests: XCTestCase {
    private func tone(_ frames: Int, channels: Int) -> [Float] {
        (0..<frames * channels).map { i in 0.4 * sin(Float(i / channels) * (0.05 + 0.03 * Float(i % channels))) }
    }

    func testLowSampleRates() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        for rate in [8000, 11025, 12000, 16000, 22050, 24000] {
            let encoder = try VelvetEncoder(sampleRate: 44100, channels: 1, mode: .constant(kbps: 24), outputRate: rate)
            XCTAssertEqual(encoder.outputRate, rate)
            let file = folder.appendingPathComponent("\(rate).mp3")
            let writer = try VelvetFileWriter(url: file, encoder: encoder)
            try writer.write(interleaved: tone(44100, channels: 1))
            try writer.close()
            let back = try AVAudioFile(forReading: file)
            XCTAssertEqual(back.processingFormat.sampleRate, Double(rate))
            XCTAssertEqual(Int(back.length), rate)
            let out = AVAudioPCMBuffer(pcmFormat: back.processingFormat, frameCapacity: AVAudioFrameCount(rate))!
            try back.read(into: out)
            XCTAssertEqual(Int(out.frameLength), rate)
            var error: Float = 0
            for i in 1000..<(Int(out.frameLength) - 1000) {
                let expected = 0.4 * sin(Float(i) * 0.05 * 44100 / Float(rate))
                let diff = out.floatChannelData![0][i] - expected
                error += diff * diff
            }
            XCTAssertLessThan(error / Float(rate - 2000), 0.001)
        }
        XCTAssertThrowsError(try VelvetEncoder(sampleRate: 44100, channels: 2, mode: .constant(kbps: 192), outputRate: 24000))
    }

    func testFileKeepsItsLengthInCoreAudio() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        for (channels, mode) in [(2, VelvetEncoder.Mode.constant(kbps: 128)), (1, .average(kbps: 70)), (2, .quality(3))] {
            let wav = folder.appendingPathComponent("in.wav"), mp3 = folder.appendingPathComponent("out.mp3")
            let format = AVAudioFormat(standardFormatWithSampleRate: 44100, channels: AVAudioChannelCount(channels))!
            let frames = 123_457
            let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(frames))!
            buffer.frameLength = AVAudioFrameCount(frames)
            let pcm = tone(frames, channels: channels)
            for ch in 0..<channels {
                for i in 0..<frames { buffer.floatChannelData![ch][i] = pcm[i * channels + ch] }
            }
            do {
                let f = try AVAudioFile(forWriting: wav, settings: format.settings)
                try f.write(from: buffer)
            }
            var last = 0.0
            try VelvetFileWriter.convert(wav, to: mp3, mode: mode) { last = $0 }
            XCTAssertEqual(last, 1)
            let back = try AVAudioFile(forReading: mp3)
            XCTAssertEqual(Int(back.length), frames)
            let out = AVAudioPCMBuffer(pcmFormat: back.processingFormat, frameCapacity: AVAudioFrameCount(frames))!
            try back.read(into: out)
            var worst: Float = 0
            for i in 3000..<Int(out.frameLength) - 3000 { worst = max(worst, abs(out.floatChannelData![0][i] - pcm[i * channels])) }
            XCTAssertLessThan(worst, 0.02)
        }
    }

    func testMonoMixAndCancelling() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let first = folder.appendingPathComponent("a.mp3"), second = folder.appendingPathComponent("b.mp3")
        let writer = try VelvetFileWriter(url: first, encoder: VelvetEncoder(sampleRate: 48000, channels: 2))
        try writer.write(interleaved: tone(96000, channels: 2))
        try writer.close()
        try VelvetFileWriter.convert(first, to: second, mode: .constant(kbps: 96), mono: true)
        let back = try AVAudioFile(forReading: second)
        XCTAssertEqual(back.processingFormat.channelCount, 1)
        XCTAssertEqual(back.length, 96000)
        try FileManager.default.removeItem(at: second)
        let task = Task {
            withUnsafeCurrentTask { $0?.cancel() }
            try VelvetFileWriter.convert(first, to: second)
        }
        do {
            try await task.value
            XCTFail("not cancelled")
        } catch { XCTAssertTrue(error is CancellationError) }
        XCTAssertFalse(FileManager.default.fileExists(atPath: second.path))
    }

    func testRatesAreConverted() throws {
        let e = try VelvetEncoder(sampleRate: 96000, channels: 2, mode: .constant(kbps: 128))
        XCTAssertEqual(e.outputRate, 48000)
        XCTAssertEqual(try VelvetEncoder(sampleRate: 44100, channels: 1, mode: .constant(kbps: 40)).outputRate, 44100)
        XCTAssertEqual(try VelvetEncoder(sampleRate: 44100, channels: 1, mode: .constant(kbps: 40), outputRate: 44100).outputRate, 44100)
    }

    func testFormatsAgree() throws {
        let ints = tone(50000, channels: 2).map { Int16($0 * 32767) }
        func run(_ push: (VelvetEncoder) throws -> Data) throws -> Data {
            let e = try VelvetEncoder(sampleRate: 48000, channels: 2, mode: .constant(kbps: 96))
            var out = try push(e)
            let end = try e.finish()
            out.append(end.data)
            out.replaceSubrange(0..<end.header.count, with: end.header)
            return out
        }
        let a = try run { try $0.push(interleaved: ints) }
        let b = try run { try $0.push(interleaved: ints.map { Float($0) / 32768 }) }
        XCTAssertEqual(a, b)
        XCTAssertEqual(a.count % 288, 0)
    }

    func testTagsAndChapters() async throws {
        let mp3 = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".mp3")
        defer { try? FileManager.default.removeItem(at: mp3) }
        var tag = VelvetTag()
        tag.title = "Zoë"
        tag.artist = "Nobody"
        tag.chapters = [.init(start: 1.5, title: "Second", link: URL(string: "https://example.com")), .init(start: 0, title: "First")]
        let writer = try VelvetFileWriter(url: mp3, encoder: VelvetEncoder(sampleRate: 44100, channels: 1, mode: .constant(kbps: 64)), tag: tag)
        try writer.write(interleaved: tone(132_300, channels: 1))
        try writer.close()
        XCTAssertEqual(try AVAudioFile(forReading: mp3).length, 132_300)
        let items = try await AVURLAsset(url: mp3).load(.metadata)
        let title = AVMetadataItem.metadataItems(from: items, filteredByIdentifier: .commonIdentifierTitle).first
            ?? AVMetadataItem.metadataItems(from: items, filteredByIdentifier: .id3MetadataTitleDescription).first
        let text = try await title?.load(.stringValue)
        XCTAssertEqual(text, "Zoë")
        let data = try Data(contentsOf: mp3)
        // the end of the last chapter, 3 seconds, in milliseconds
        XCTAssertNotNil(data.range(of: Data("ch1\0".utf8) + Data([0, 0, 0x05, 0xdc, 0, 0, 0x0b, 0xb8])))
        tag.cover = Data([1, 2, 3])
        XCTAssertThrowsError(try tag.data(duration: 1))
    }

    /// A WAV file of floats in a new folder.
    private func wav(_ name: String, rate: Double = 44100, channels: Int = 2, frames: Int = 60000) throws -> URL {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: AVAudioChannelCount(channels))!
        let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(frames))!
        buffer.frameLength = AVAudioFrameCount(frames)
        let pcm = tone(frames, channels: channels)
        for ch in 0..<channels {
            for i in 0..<frames { buffer.floatChannelData![ch][i] = pcm[i * channels + ch] }
        }
        let url = folder.appendingPathComponent(name)
        try AVAudioFile(forWriting: url, settings: format.settings).write(from: buffer)
        return url
    }

    private func names(_ folder: URL) throws -> [String] {
        try FileManager.default.contentsOfDirectory(atPath: folder.path).sorted()
    }

    func testConvertNeverWritesOverItsSource() throws {
        let source = try wav("in.wav")
        let folder = source.deletingLastPathComponent()
        defer { try? FileManager.default.removeItem(at: folder) }
        let before = try Data(contentsOf: source)
        let link = folder.appendingPathComponent("link.mp3"), second = folder.appendingPathComponent("second.mp3")
        try FileManager.default.createSymbolicLink(at: link, withDestinationURL: source)
        try FileManager.default.linkItem(at: source, to: second)
        let spelled = folder.appendingPathComponent("x/../in.wav")
        for destination in [source, link, second, spelled] {
            XCTAssertThrowsError(try VelvetFileWriter.convert(source, to: destination), destination.lastPathComponent) {
                XCTAssertEqual($0 as? VelvetEncoder.Failure, .sameFile)
                XCTAssertTrue($0.localizedDescription.contains("same file"))
            }
            XCTAssertEqual(try Data(contentsOf: source), before)
        }
        XCTAssertEqual(try names(folder), ["in.wav", "link.mp3", "second.mp3"])
    }

    func testConvertLeavesAnOlderFileWholeAfterAFailure() async throws {
        let source = try wav("in.wav", frames: 600_000)
        let folder = source.deletingLastPathComponent()
        defer { try? FileManager.default.removeItem(at: folder) }
        let mp3 = folder.appendingPathComponent("out.mp3"), old = Data("older".utf8)
        try old.write(to: mp3)
        // a source that cannot be read
        let noise = folder.appendingPathComponent("noise.wav")
        try Data("RIFF and nothing more".utf8).write(to: noise)
        XCTAssertThrowsError(try VelvetFileWriter.convert(noise, to: mp3))
        // a tag that cannot be written
        var tag = VelvetTag()
        tag.cover = Data([1, 2, 3])
        XCTAssertThrowsError(try VelvetFileWriter.convert(source, to: mp3, tag: tag))
        // settings that the encoder refuses
        XCTAssertThrowsError(try VelvetFileWriter.convert(source, to: mp3, mode: .constant(kbps: 100)))
        // a task that is cancelled
        let task = Task {
            withUnsafeCurrentTask { $0?.cancel() }
            try VelvetFileWriter.convert(source, to: mp3)
        }
        do {
            try await task.value
            XCTFail("not cancelled")
        } catch { XCTAssertTrue(error is CancellationError) }
        XCTAssertEqual(try Data(contentsOf: mp3), old)
        XCTAssertEqual(try names(folder), ["in.wav", "noise.wav", "out.mp3"])
        // a folder that is in the way
        let inTheWay = folder.appendingPathComponent("folder.mp3")
        try FileManager.default.createDirectory(at: inTheWay.appendingPathComponent("inside"), withIntermediateDirectories: true)
        XCTAssertThrowsError(try VelvetFileWriter.convert(source, to: inTheWay))
        XCTAssertEqual(try names(folder), ["folder.mp3", "in.wav", "noise.wav", "out.mp3"])
        // and when all is well, the new file takes the place of the old one, also through a link
        let link = folder.appendingPathComponent("link.mp3")
        try FileManager.default.createSymbolicLink(at: link, withDestinationURL: mp3)
        try VelvetFileWriter.convert(source, to: link, mode: .constant(kbps: 64))
        XCTAssertEqual(try AVAudioFile(forReading: mp3).length, 600_000)
        XCTAssertEqual(try FileManager.default.destinationOfSymbolicLink(atPath: link.path), mp3.path)
        XCTAssertEqual(try names(folder), ["folder.mp3", "in.wav", "link.mp3", "noise.wav", "out.mp3"])
    }

    func testOtherSampleRatesAreRefusedBeforeAFileIsMade() throws {
        let source = try wav("in.wav", rate: 37800, channels: 1)
        let folder = source.deletingLastPathComponent()
        defer { try? FileManager.default.removeItem(at: folder) }
        XCTAssertThrowsError(try VelvetFileWriter.convert(source, to: folder.appendingPathComponent("out.mp3"))) {
            XCTAssertEqual(($0 as? VelvetEncoder.Failure)?.code, 2)
            XCTAssertTrue($0.localizedDescription.contains("sample rate"))
        }
        XCTAssertEqual(try names(folder), ["in.wav"])
    }

    func testWriterLeavesNoFileItCannotOpen() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        // new files that nobody may open
        let mask = umask(0o777)
        defer { umask(mask) }
        XCTAssertThrowsError(try VelvetFileWriter(url: folder.appendingPathComponent("a.mp3"), encoder: VelvetEncoder(sampleRate: 44100, channels: 2)))
        XCTAssertEqual(try names(folder), [])
    }

    func testOnlySamplesThatWereTakenCount() throws {
        let mp3 = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".mp3")
        defer { try? FileManager.default.removeItem(at: mp3) }
        var tag = VelvetTag()
        tag.chapters = [.init(start: 0, title: "All")]
        let writer = try VelvetFileWriter(url: mp3, encoder: VelvetEncoder(sampleRate: 44100, channels: 2, mode: .constant(kbps: 64)), tag: tag)
        // half a sample too many: refused, and so not part of the length
        XCTAssertThrowsError(try writer.write(interleaved: tone(44100, channels: 2) + [0]))
        XCTAssertThrowsError(try writer.write(interleaved: [Int16](repeating: 0, count: 88201)))
        try writer.write(interleaved: tone(44100, channels: 2))
        try writer.close()
        XCTAssertEqual(try AVAudioFile(forReading: mp3).length, 44100)
        // the chapter ends after one second
        XCTAssertNotNil(try Data(contentsOf: mp3).range(of: Data("ch0\0".utf8) + Data([0, 0, 0, 0, 0, 0, 0x03, 0xe8])))
    }

    func testBuffersOfEveryKind() throws {
        let frames = 50000
        let pcm = tone(frames, channels: 2).map { Float(Int16($0 * 32767)) / 32768 }
        func run(_ format: AVAudioFormat?, _ fill: (AVAudioPCMBuffer) -> Void) throws -> Data {
            let buffer = AVAudioPCMBuffer(pcmFormat: try XCTUnwrap(format), frameCapacity: AVAudioFrameCount(frames))!
            buffer.frameLength = AVAudioFrameCount(frames)
            fill(buffer)
            let e = try VelvetEncoder(sampleRate: 48000, channels: 2, mode: .constant(kbps: 96))
            var out = try e.push(buffer)
            let end = try e.finish()
            out.append(end.data)
            out.replaceSubrange(0..<end.header.count, with: end.header)
            return out
        }
        func format(_ kind: AVAudioCommonFormat, interleaved: Bool, channels: AVAudioChannelCount = 2) -> AVAudioFormat? {
            AVAudioFormat(commonFormat: kind, sampleRate: 48000, channels: channels, interleaved: interleaved)
        }
        let a = try run(format(.pcmFormatFloat32, interleaved: false)) { b in
            for i in 0..<frames * 2 { b.floatChannelData![i % 2][i / 2] = pcm[i] }
        }
        XCTAssertEqual(a.count % 288, 0)
        XCTAssertEqual(a, try run(format(.pcmFormatFloat32, interleaved: true)) { b in
            for i in 0..<frames * 2 { b.floatChannelData![0][i] = pcm[i] }
        })
        XCTAssertEqual(a, try run(format(.pcmFormatInt16, interleaved: false)) { b in
            for i in 0..<frames * 2 { b.int16ChannelData![i % 2][i / 2] = Int16(pcm[i] * 32768) }
        })
        XCTAssertEqual(a, try run(format(.pcmFormatInt16, interleaved: true)) { b in
            for i in 0..<frames * 2 { b.int16ChannelData![0][i] = Int16(pcm[i] * 32768) }
        })
        for kind in [AVAudioCommonFormat.pcmFormatInt32, .pcmFormatFloat64] {
            for interleaved in [false, true] {
                XCTAssertThrowsError(try run(format(kind, interleaved: interleaved)) { _ in }) {
                    XCTAssertEqual($0 as? VelvetEncoder.Failure, .unsupportedFormat)
                    XCTAssertTrue($0.localizedDescription.contains("Float32 or Int16"))
                }
            }
        }
        // more channels than the encoder has
        let layout = try XCTUnwrap(AVAudioChannelLayout(layoutTag: kAudioChannelLayoutTag_MPEG_5_1_A))
        XCTAssertThrowsError(try run(AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: 48000, interleaved: false, channelLayout: layout)) { _ in }) {
            XCTAssertEqual(($0 as? VelvetEncoder.Failure)?.code, 1)
            XCTAssertTrue($0.localizedDescription.contains("channels"))
        }
        XCTAssertThrowsError(try VelvetEncoder(sampleRate: 48000, channels: 6)) { XCTAssertEqual(($0 as? VelvetEncoder.Failure)?.code, 1) }
    }

    func testErrors() throws {
        XCTAssertThrowsError(try VelvetEncoder(sampleRate: 22051, channels: 2)) { XCTAssertTrue($0.localizedDescription.contains("sample rate")) }
        XCTAssertThrowsError(try VelvetEncoder(sampleRate: 44100, channels: 2, mode: .constant(kbps: -1)))
        let e = try VelvetEncoder(sampleRate: 44100, channels: 2)
        XCTAssertThrowsError(try e.push(interleaved: [Float](repeating: 0, count: 3)))
        let end = try e.finish()
        XCTAssertGreaterThan(end.header.count, 0)
        XCTAssertThrowsError(try e.push(interleaved: [Float](repeating: 0, count: 2)))
        XCTAssertThrowsError(try e.push(interleaved: [Int16](repeating: 0, count: 2)))
        XCTAssertThrowsError(try e.finish()) { XCTAssertEqual(($0 as? VelvetEncoder.Failure)?.code, 5) }
    }
}
