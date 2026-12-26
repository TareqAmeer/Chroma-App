import AVFoundation
import CoreImage
import ImageIO
import UIKit
import UniformTypeIdentifiers

enum Fixtures {
    static let dir: URL = {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("fixtures", isDirectory: true)
        try? FileManager.default.removeItem(at: url)
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }()
    static let clipFrames = 30
    static let clipFPS: Int32 = 15

    static func picture(_ size: CGSize, draw: (CGContext) -> Void) -> CGImage {
        let c = CGContext(data: nil, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8, bytesPerRow: 0,
                          space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
        draw(c)
        return c.makeImage()!
    }

    static func jpeg(_ name: String, _ image: CGImage, orientation: Int = 1, contentID: String? = nil) throws -> URL {
        let url = dir.appendingPathComponent(name)
        let d = CGImageDestinationCreateWithURL(url as CFURL, UTType.jpeg.identifier as CFString, 1, nil)!
        var props: [CFString: Any] = [kCGImagePropertyOrientation: orientation]
        if let contentID = contentID { props[kCGImagePropertyMakerAppleDictionary] = ["17": contentID] }
        CGImageDestinationAddImage(d, image, props as CFDictionary)
        guard CGImageDestinationFinalize(d) else { throw CocoaError(.fileWriteUnknown) }
        return url
    }

    /// Grey frames that brighten with time, so a wrong or missing frame is visible in the saved clip.
    static func movie(_ name: String, size: CGSize, transform: CGAffineTransform = .identity, tint: CGColor,
                      contentID: String? = nil) async throws -> URL {
        let url = dir.appendingPathComponent(name)
        let writer = try AVAssetWriter(outputURL: url, fileType: contentID == nil ? .mp4 : .mov)
        let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: size.width, AVVideoHeightKey: size.height
        ])
        input.transform = transform
        let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
            kCVPixelBufferWidthKey as String: size.width, kCVPixelBufferHeightKey as String: size.height
        ])
        writer.add(input)
        var stillTime: AVAssetWriterInputMetadataAdaptor?
        if let contentID = contentID {
            let id = AVMutableMetadataItem()
            id.keySpace = .quickTimeMetadata
            id.key = "com.apple.quicktime.content.identifier" as NSString
            id.value = contentID as NSString
            id.dataType = "com.apple.metadata.datatype.UTF-8"
            writer.metadata = [id]
            let spec: [CFString: Any] = [
                kCMMetadataFormatDescriptionMetadataSpecificationKey_Identifier: "mdta/com.apple.quicktime.still-image-time",
                kCMMetadataFormatDescriptionMetadataSpecificationKey_DataType: "com.apple.metadata.datatype.int8"
            ]
            var desc: CMFormatDescription?
            CMMetadataFormatDescriptionCreateWithMetadataSpecifications(allocator: nil, metadataType: kCMMetadataFormatType_Boxed,
                metadataSpecifications: [spec] as CFArray, formatDescriptionOut: &desc)
            let meta = AVAssetWriterInput(mediaType: .metadata, outputSettings: nil, sourceFormatHint: desc)
            stillTime = AVAssetWriterInputMetadataAdaptor(assetWriterInput: meta)
            writer.add(meta)
        }
        guard writer.startWriting() else { throw writer.error! }
        writer.startSession(atSourceTime: .zero)
        if let stillTime = stillTime {
            let item = AVMutableMetadataItem()
            item.keySpace = .quickTimeMetadata
            item.key = "com.apple.quicktime.still-image-time" as NSString
            item.value = 0 as NSNumber
            item.dataType = "com.apple.metadata.datatype.int8"
            stillTime.append(AVTimedMetadataGroup(items: [item], timeRange: CMTimeRange(
                start: CMTime(value: 1, timescale: 1), duration: CMTime(value: 1, timescale: 100))))
            stillTime.assetWriterInput.markAsFinished()
        }
        let ci = CIContext()
        for i in 0..<clipFrames {
            while !input.isReadyForMoreMediaData { try await Task.sleep(nanoseconds: 5_000_000) }
            let level = CGFloat(40 + i * 6) / 255
            let frame = picture(size) { c in
                c.setFillColor(CGColor(srgbRed: level, green: level, blue: level, alpha: 1)); c.fill(CGRect(origin: .zero, size: size))
                c.setFillColor(tint); c.fill(CGRect(x: 0, y: size.height * 0.75, width: size.width * 0.25, height: size.height * 0.25))
            }
            var buffer: CVPixelBuffer?
            CVPixelBufferPoolCreatePixelBuffer(nil, adaptor.pixelBufferPool!, &buffer)
            ci.render(CIImage(cgImage: frame), to: buffer!)
            adaptor.append(buffer!, withPresentationTime: CMTime(value: CMTimeValue(i), timescale: clipFPS))
        }
        input.markAsFinished()
        await writer.finishWriting()
        if writer.status != .completed { throw writer.error ?? CocoaError(.fileWriteUnknown) }
        return url
    }
}
