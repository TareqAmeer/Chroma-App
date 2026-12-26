import AVFoundation
import CoreImage
import Foundation
import Photos
import UniformTypeIdentifiers

enum PhotosEditError: LocalizedError {
    case assetMissing, notEditable, noInput, stillUnreadable, clipRequired, clipUnreadable, notLivePhoto, notSaved
    case formatUnsupported

    var errorDescription: String? {
        switch self {
        case .assetMissing: return "This photo is no longer in Apple Photos, or Chromasmith has no access to it."
        case .notEditable: return "Apple Photos does not allow edits to this photo."
        case .noInput: return "Apple Photos could not provide the original. Check your connection if it is stored in iCloud, then try again."
        case .stillUnreadable: return "The edited picture could not be read."
        case .clipRequired: return "The motion of this Live Photo is missing. Import it from Photos again, then save."
        case .clipUnreadable: return "The edited motion of this Live Photo could not be read."
        case .notLivePhoto: return "Apple Photos could not open the motion of this Live Photo."
        case .notSaved: return "Apple Photos did not save the edit."
        case .formatUnsupported: return "Apple Photos needs a JPEG for this edit."
        }
    }
}

// Writes a finished render back to its Photos asset as a non-destructive edit: the original resources (RAW, JPEG,
// Live Photo movie) stay untouched and Photos offers Revert. No Capacitor here, so test/ios-photokit can drive the
// same code against a real photo library.
enum PhotosEditSaver {
    static let formatIdentifier = "com.tareq.chromasmith.photos-recipe"
    static let formatVersion = "1"

    static func canRead(_ adjustment: PHAdjustmentData) -> Bool {
        adjustment.formatIdentifier == formatIdentifier && adjustment.formatVersion == formatVersion
    }

    static func imageAsset(_ identifier: String) -> PHAsset? {
        let asset = PHAsset.fetchAssets(withLocalIdentifiers: [identifier], options: nil).firstObject
        return asset?.mediaType == .image ? asset : nil
    }

    static func requestInput(for asset: PHAsset, completion: @escaping (PHContentEditingInput?) -> Void) {
        let options = PHContentEditingInputRequestOptions()
        options.isNetworkAccessAllowed = true
        // Claiming our own adjustments makes Photos hand over the unedited original instead of our last render.
        options.canHandleAdjustmentData = canRead
        asset.requestContentEditingInput(with: options) { input, _ in completion(input) }
    }

    /// `still` is the edited picture as a JPEG. `clip` is the edited movie of a Live Photo, on the same timeline as
    /// the original one; it is required for a Live Photo, because saving only a picture would drop the motion.
    static func save(assetIdentifier: String, still: URL, clip: URL?, recipe: Data,
                     completion: @escaping (Error?) -> Void) {
        guard let asset = imageAsset(assetIdentifier) else { completion(PhotosEditError.assetMissing); return }
        guard asset.canPerform(.content) else { completion(PhotosEditError.notEditable); return }
        guard UTType(filenameExtension: still.pathExtension.lowercased()) == .jpeg else {
            completion(PhotosEditError.formatUnsupported); return
        }
        let isLive = asset.mediaSubtypes.contains(.photoLive)
        if isLive && clip == nil { completion(PhotosEditError.clipRequired); return }
        requestInput(for: asset) { input in
            guard let input = input else { completion(PhotosEditError.noInput); return }
            let output = PHContentEditingOutput(contentEditingInput: input)
            output.adjustmentData = PHAdjustmentData(formatIdentifier: formatIdentifier, formatVersion: formatVersion, data: recipe)
            let commit = {
                PHPhotoLibrary.shared().performChanges({
                    PHAssetChangeRequest(for: asset).contentEditingOutput = output
                }) { saved, error in completion(error ?? (saved ? nil : PhotosEditError.notSaved)) }
            }
            if isLive, let clip = clip {
                renderLivePhoto(input: input, output: output, still: still, clip: clip) { error in
                    if let error = error { completion(error) } else { commit() }
                }
                return
            }
            do {
                // The type-less URL is always a JPEG one, whatever the original is (RAW and HEIC included).
                try FileManager.default.copyItem(at: still, to: output.renderedContentURL)
            } catch { completion(error); return }
            commit()
        }
    }

    private static func renderLivePhoto(input: PHContentEditingInput, output: PHContentEditingOutput, still: URL, clip: URL,
                                        completion: @escaping (Error?) -> Void) {
        guard input.livePhoto != nil, let context = PHLivePhotoEditingContext(livePhotoEditingInput: input) else {
            completion(PhotosEditError.notLivePhoto); return
        }
        guard let picture = CIImage(contentsOf: still, options: [.applyOrientationProperty: true]) else {
            completion(PhotosEditError.stillUnreadable); return
        }
        guard let frames = ClipFrames(url: clip) else { completion(PhotosEditError.clipUnreadable); return }
        context.frameProcessor = { frame, _ in
            let source = frame.type == .photo ? picture : frames.image(at: frame.time)
            guard let source = source else { return nil }
            // renderScale is this pass's size relative to the full photo: keep the picture's own shape (it may be
            // cropped), so the still and the motion always match each other.
            let width = max(2, (picture.extent.width * frame.renderScale / 2).rounded() * 2)
            let height = max(2, (picture.extent.height * frame.renderScale / 2).rounded() * 2)
            return source
                .transformed(by: CGAffineTransform(scaleX: width / source.extent.width, y: height / source.extent.height))
                .cropped(to: CGRect(x: 0, y: 0, width: width, height: height))
        }
        context.saveLivePhoto(to: output) { saved, error in
            // Capturing the context keeps it alive until Photos has finished with it.
            context.frameProcessor = nil
            if frames.failed { completion(PhotosEditError.clipUnreadable); return }
            completion(error ?? (saved ? nil : PhotosEditError.notSaved))
        }
    }
}

/// Frames of a movie by time. Photos asks for them in order, so this reads forward and only starts over when asked to go back.
final class ClipFrames {
    private let asset: AVURLAsset
    private let track: AVAssetTrack
    private var reader: AVAssetReader?
    private var output: AVAssetReaderTrackOutput?
    private var current: (time: Double, image: CIImage)?
    private var next: (time: Double, image: CIImage)?
    private let lock = NSLock()
    private(set) var failed = false

    init?(url: URL) {
        asset = AVURLAsset(url: url, options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
        guard let video = asset.tracks(withMediaType: .video).first else { return nil }
        track = video
        guard restart() else { return nil }
    }

    /// The frame showing at `time`; the last one when `time` is past the end.
    func image(at time: CMTime) -> CIImage? {
        lock.lock()
        defer { lock.unlock() }
        let wanted = time.seconds + 0.001
        if let now = current, now.time > wanted, !restart() { failed = true; return nil }
        while let upcoming = next, current == nil || upcoming.time <= wanted {
            current = upcoming
            next = read()
        }
        if reader?.status == .failed || current == nil { failed = true; return nil }
        return current?.image
    }

    private func restart() -> Bool {
        reader?.cancelReading()
        current = nil
        next = nil
        guard let fresh = try? AVAssetReader(asset: asset) else { return false }
        let frames = AVAssetReaderTrackOutput(track: track, outputSettings: [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA
        ])
        guard fresh.canAdd(frames) else { return false }
        fresh.add(frames)
        guard fresh.startReading() else { return false }
        reader = fresh
        output = frames
        next = read()
        return next != nil
    }

    private func read() -> (time: Double, image: CIImage)? {
        while let sample = output?.copyNextSampleBuffer() {
            if let pixels = CMSampleBufferGetImageBuffer(sample) {
                return (CMSampleBufferGetPresentationTimeStamp(sample).seconds, CIImage(cvPixelBuffer: pixels))
            }
        }
        return nil
    }
}
