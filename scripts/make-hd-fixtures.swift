// Regenerates h264-1080.mp4, hevc-1080.mp4 and hevc-hdr.mp4 in
// crates/core/tests/fixtures/codecs: silent clips shaped like the ones phones
// record, 1080p BT.709 in both codecs and 10-bit HLG BT.2020. The picture is synthetic (red left, blue right, with
// a white square), written as YCbCr straight into Apple's own encoders.
// Usage (macOS): swift scripts/make-hd-fixtures.swift OUTPUT_DIR
import AVFoundation
import VideoToolbox

struct Clip {
    let name: String, codec: AVVideoCodecType, width: Int, height: Int, deep: Bool
    let kr: Double, kb: Double
    let colour: [String: String]
}
let clips = [
    Clip(name: "h264-1080.mp4", codec: .h264, width: 1920, height: 1080, deep: false, kr: 0.2126, kb: 0.0722, colour: [
        AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
        AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
        AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
    ]),
    Clip(name: "hevc-1080.mp4", codec: .hevc, width: 1920, height: 1080, deep: false, kr: 0.2126, kb: 0.0722, colour: [
        AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
        AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
        AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
    ]),
    Clip(name: "hevc-hdr.mp4", codec: .hevc, width: 640, height: 360, deep: true, kr: 0.2627, kb: 0.0593, colour: [
        AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_2020,
        AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_2100_HLG,
        AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_2020,
    ]),
]
guard CommandLine.arguments.count == 2 else { fatalError("Usage: make-hd-fixtures.swift OUTPUT_DIR") }
let folder = URL(fileURLWithPath: CommandLine.arguments[1])

for clip in clips {
    let url = folder.appendingPathComponent(clip.name)
    try? FileManager.default.removeItem(at: url)
    let writer = try AVAssetWriter(outputURL: url, fileType: .mp4)
    let profile = clip.codec == .h264 ? kVTProfileLevel_H264_High_AutoLevel
        : clip.deep ? kVTProfileLevel_HEVC_Main10_AutoLevel : kVTProfileLevel_HEVC_Main_AutoLevel
    let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
        AVVideoCodecKey: clip.codec, AVVideoWidthKey: clip.width, AVVideoHeightKey: clip.height,
        AVVideoColorPropertiesKey: clip.colour,
        AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: 400_000, AVVideoProfileLevelKey: profile as String],
    ])
    let format = clip.deep ? kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange : kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
    let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [
        kCVPixelBufferPixelFormatTypeKey as String: format,
        kCVPixelBufferWidthKey as String: clip.width, kCVPixelBufferHeightKey as String: clip.height,
    ])
    writer.add(input)
    guard writer.startWriting() else { throw writer.error! }
    writer.startSession(atSourceTime: .zero)

    // Video-range YCbCr for an RGB colour, in this clip's matrix and depth.
    func ycc(_ r: Double, _ g: Double, _ b: Double) -> [UInt16] {
        let y = clip.kr * r + (1 - clip.kr - clip.kb) * g + clip.kb * b
        let cb = (b - y) / (2 * (1 - clip.kb)), cr = (r - y) / (2 * (1 - clip.kr))
        let scale = clip.deep ? 4.0 : 1.0
        let shift: UInt16 = clip.deep ? 6 : 0
        return [16 + 219 * y, 128 + 224 * cb, 128 + 224 * cr].map { UInt16(($0 * scale).rounded()) << shift }
    }
    let red = ycc(200 / 255, 40 / 255, 40 / 255), blue = ycc(40 / 255, 40 / 255, 200 / 255), white = ycc(1, 1, 1)
    let side = clip.height / 6 / 2 * 2, top = (clip.height - side) / 2 / 2 * 2

    for n in 0..<25 {
        while !input.isReadyForMoreMediaData { usleep(2000) }
        var made: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, adaptor.pixelBufferPool!, &made)
        let buffer = made!
        let left = (clip.width - side) * n / 24 / 2 * 2
        func colour(_ x: Int, _ y: Int) -> [UInt16] {
            if x >= left && x < left + side && y >= top && y < top + side { return white }
            return x < clip.width / 2 ? red : blue
        }
        CVPixelBufferLockBaseAddress(buffer, [])
        for plane in 0..<2 {
            let base = CVPixelBufferGetBaseAddressOfPlane(buffer, plane)!
            let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane)
            for y in 0..<(clip.height >> plane) {
                let row = base + y * stride
                for x in 0..<(clip.width >> plane) {
                    let value = colour(x << plane, y << plane)
                    let samples = plane == 0 ? [value[0]] : [value[1], value[2]]
                    for (i, sample) in samples.enumerated() {
                        let at = x * samples.count + i
                        if clip.deep {
                            row.storeBytes(of: sample, toByteOffset: at * 2, as: UInt16.self)
                        } else {
                            row.storeBytes(of: UInt8(sample), toByteOffset: at, as: UInt8.self)
                        }
                    }
                }
            }
        }
        CVPixelBufferUnlockBaseAddress(buffer, [])
        guard adaptor.append(buffer, withPresentationTime: CMTime(value: CMTimeValue(n), timescale: 25)) else { throw writer.error! }
    }
    input.markAsFinished()
    let done = DispatchSemaphore(value: 0)
    writer.finishWriting { done.signal() }
    done.wait()
    guard writer.status == .completed else { throw writer.error! }
    print(clip.name)
}
