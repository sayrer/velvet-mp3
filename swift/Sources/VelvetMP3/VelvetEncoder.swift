import CVelvetMP3
import Foundation

/// An MP3 encoder that takes audio piece by piece.
///
///     let encoder = try VelvetEncoder(sampleRate: 44100, channels: 2, mode: .constant(kbps: 128))
///     file.write(try encoder.push(interleaved: samples))      // as often as needed
///     let end = try encoder.finish()
///     file.write(end.data)
///     // then put `end.header` over the start of the file
///
/// `VelvetFileWriter` does all that for a file. An encoder may move between threads, but only one may use it at a time.
public final class VelvetEncoder {
    public enum Mode: Equatable, Sendable {
        /// MPEG-1 accepts 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256 or 320 kbps.
        /// MPEG-2 and 2.5 accept 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144 or 160 kbps.
        case constant(kbps: Int)
        /// Any average from 32 to 320 kbps for MPEG-1 or 8 to 160 kbps for MPEG-2 and 2.5.
        case average(kbps: Int)
        /// 0 is the best, below 10 the smallest. The sizes are close to those of LAME's `-V`.
        case quality(Float)
    }

    /// An `velvet_status` of the C library, or one of the two below.
    public struct Failure: Error, Equatable, LocalizedError {
        public let code: UInt32
        /// An `AVAudioPCMBuffer` whose samples are neither `Float32` nor `Int16`.
        public static let unsupportedFormat = Failure(code: 1000)
        /// `VelvetFileWriter.convert` was asked to write over its own source.
        public static let sameFile = Failure(code: 1001)

        public var errorDescription: String? {
            switch self {
            case .unsupportedFormat: return "only buffers of Float32 or Int16 samples are supported"
            case .sameFile: return "the source and the destination are the same file"
            default: return String(cString: velvet_error_text(velvet_status(rawValue: code)))
            }
        }
    }

    public struct End {
        /// The last frames.
        public let data: Data
        /// Replaces the first bytes of the stream: length, seek points, and what to cut for gapless playback.
        public let header: Data
    }

    public let channels: Int
    public let sampleRate: Int
    /// Sample rate of the MP3 stream.
    public var outputRate: Int { Int(velvet_output_rate(encoder)) }
    private let encoder: OpaquePointer

    /// - Parameters:
    ///   - sampleRate: Of the input: 8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000, 64000, 88200, 96000,
    ///     176400 or 192000.
    ///   - channels: 1 or 2.
    ///   - threads: 0 for one per processor core. The output is the same for any number.
    ///   - live: Delay the output by about one second instead of six, at a small loss in quality.
    ///   - outputRate: MPEG-1 (32000, 44100, 48000), MPEG-2 (16000, 22050, 24000) or MPEG-2.5
    ///     (8000, 11025, 12000). Nil uses MPEG-1 when the requested bitrate allows it.
    public init(sampleRate: Int, channels: Int, mode: Mode = .quality(2), threads: Int = 0, live: Bool = false, outputRate: Int? = nil) throws {
        var c = velvet_defaults(UInt32(clamping: sampleRate), UInt32(clamping: channels))
        switch mode {
        case .constant(let kbps):
            c.mode = Int32(VELVET_CBR.rawValue)
            c.kbps = UInt32(clamping: kbps)
        case .average(let kbps):
            c.mode = Int32(VELVET_ABR.rawValue)
            c.kbps = UInt32(clamping: kbps)
        case .quality(let quality):
            c.mode = Int32(VELVET_VBR.rawValue)
            c.quality = quality
        }
        c.threads = UInt32(clamping: threads)
        c.live = live ? 1 : 0
        c.output_rate = UInt32(clamping: outputRate ?? 0)
        var status = VELVET_OK
        guard let e = velvet_new(&c, &status) else { throw Failure(code: status.rawValue) }
        encoder = e
        self.channels = channels
        self.sampleRate = sampleRate
    }

    deinit { velvet_free(encoder) }

    private func output(_ status: velvet_status) throws -> Data {
        guard status == VELVET_OK else { throw Failure(code: status.rawValue) }
        let n = velvet_output_size(encoder)
        return n > 0 ? Data(bytes: velvet_output(encoder), count: n) : Data()
    }

    /// Takes samples of all channels in turn, with a full scale of 1. Returns the frames that are ready.
    public func push(interleaved pcm: UnsafeBufferPointer<Float>) throws -> Data {
        guard pcm.count % channels == 0 else { throw Failure(code: VELVET_BAD_CHANNELS.rawValue) }
        return try output(velvet_push_interleaved(encoder, pcm.baseAddress, pcm.count / channels))
    }

    public func push(interleaved pcm: [Float]) throws -> Data {
        try pcm.withUnsafeBufferPointer { try push(interleaved: $0) }
    }

    /// The same for 16-bit samples.
    public func push(interleaved pcm: UnsafeBufferPointer<Int16>) throws -> Data {
        guard pcm.count % channels == 0 else { throw Failure(code: VELVET_BAD_CHANNELS.rawValue) }
        return try output(velvet_push_interleaved_i16(encoder, pcm.baseAddress, pcm.count / channels))
    }

    public func push(interleaved pcm: [Int16]) throws -> Data {
        try pcm.withUnsafeBufferPointer { try push(interleaved: $0) }
    }

    /// Takes one buffer per channel. `right` is ignored for mono.
    public func push(left: UnsafePointer<Float>, right: UnsafePointer<Float>?, frames: Int) throws -> Data {
        try output(velvet_push(encoder, left, right, frames))
    }

    /// Encodes what is left. The encoder takes no more input after that.
    public func finish() throws -> End {
        let data = try output(velvet_finish(encoder))
        return End(data: data, header: Data(bytes: velvet_header(encoder), count: velvet_header_size(encoder)))
    }
}

#if canImport(AVFAudio)
import AVFAudio

extension VelvetEncoder {
    /// Takes a buffer of `Float32` or `Int16` samples with the sample rate and channels of the encoder. Other sample
    /// formats throw `Failure.unsupportedFormat`: convert them first, with `AVAudioConverter` for one.
    public func push(_ buffer: AVAudioPCMBuffer) throws -> Data {
        let format = buffer.format
        guard Int(format.channelCount) == channels else { throw Failure(code: VELVET_BAD_CHANNELS.rawValue) }
        guard Int(format.sampleRate) == sampleRate else { throw Failure(code: VELVET_BAD_SAMPLE_RATE.rawValue) }
        guard format.commonFormat == .pcmFormatFloat32 || format.commonFormat == .pcmFormatInt16 else { throw Failure.unsupportedFormat }
        let frames = Int(buffer.frameLength)
        if let pcm = buffer.floatChannelData {
            if format.isInterleaved {
                return try push(interleaved: UnsafeBufferPointer(start: pcm[0], count: frames * channels))
            }
            return try push(left: pcm[0], right: channels == 2 ? pcm[1] : nil, frames: frames)
        }
        guard let pcm = buffer.int16ChannelData else { throw Failure.unsupportedFormat }
        if format.isInterleaved || channels == 1 {
            return try push(interleaved: UnsafeBufferPointer(start: pcm[0], count: frames * channels))
        }
        var both = [Int16](repeating: 0, count: frames * 2)
        for i in 0..<frames {
            both[2 * i] = pcm[0][i]
            both[2 * i + 1] = pcm[1][i]
        }
        return try push(interleaved: both)
    }
}
#endif
