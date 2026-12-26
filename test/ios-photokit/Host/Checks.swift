import AVFoundation
import CoreImage
import Photos
import SwiftUI
import UniformTypeIdentifiers

@MainActor
final class Checks: ObservableObject {
    @Published var status = "RUNNING"
    @Published var log = ""
    private var failed = 0
    private let ci = CIContext()
    private let recipe = Data(#"{"sliders":{"adj-exp":"20"}}"#.utf8)

    // Simulator processes can write to the Mac's own /tmp: the workflow prints this file even when a run hangs.
    private let file: FileHandle? = {
        let path = "/tmp/photokit-results.log"
        FileManager.default.createFile(atPath: path, contents: nil)
        return FileHandle(forWritingAtPath: path)
    }()
    func note(_ text: String) { log += text + "\n"; file?.write(Data((text + "\n").utf8)) }
    func expect(_ ok: Bool, _ label: String) { if !ok { failed += 1 }; note((ok ? "ok   " : "FAIL ") + label) }

    func run() async {
        note("iOS \(UIDevice.current.systemVersion)")
        let access = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
        expect(access == .authorized, "library access")
        await section("still") { try await self.stillCase() }
        for name in ["canon.dng", "panasonic.rw2"] {
            await section("raw \(name)") { try await self.rawCase(name, paired: false) }
            await section("raw+jpeg \(name)") { try await self.rawCase(name, paired: true) }
        }
        await section("live uncropped") { try await self.liveCase(edited: CGSize(width: 480, height: 640), clip: CGSize(width: 240, height: 320)) }
        await section("live cropped") { try await self.liveCase(edited: CGSize(width: 400, height: 400), clip: CGSize(width: 200, height: 200)) }
        await section("app to photos") { try await self.appCase() }
        status = "DONE \(failed) failed"
        note(status)
    }

    private func section(_ name: String, _ body: () async throws -> Void) async {
        note("[\(name)]")
        do { try await body() } catch { expect(false, "\(name): \(error as NSError)") }
    }

    // MARK: cases

    private func stillCase() async throws {
        let id = try await create([(.photo, try original("still.jpg"))])
        try await saveAndRevert(id, edited: CGSize(width: 300, height: 200))
    }

    private func rawCase(_ name: String, paired: Bool) async throws {
        let raw = Bundle.main.url(forResource: "samples/" + name, withExtension: nil)!
        let id = try await create(paired ? [(.photo, try original("pair.jpg")), (.alternatePhoto, raw)] : [(.photo, raw)])
        let before = resources(id)
        expect(before.contains(where: isRaw), "library holds the RAW: \(describe(before))")
        try await saveAndRevert(id, edited: CGSize(width: 300, height: 200))
        expect(resources(id).contains(where: isRaw), "RAW is still there")
    }

    private func liveCase(edited: CGSize, clip: CGSize) async throws {
        let (id, _, _) = try await livePhoto()
        expect(asset(id).mediaSubtypes.contains(.photoLive), "library sees a Live Photo")

        let missing = await save(id, still: try render(edited), clip: nil)
        expect((missing as? PhotosEditError) == .clipRequired, "saving without the clip is refused, not flattened")

        let graded = try await Fixtures.movie("graded-\(UUID().uuidString).mp4", size: clip, tint: CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1))
        try await saveAndRevert(id, edited: edited, clip: graded)
    }

    /// Stored sideways with a rotation flag, the way an iPhone stores a portrait shot.
    private func livePhoto() async throws -> (id: String, still: URL, movie: URL) {
        let tag = UUID().uuidString
        let still = try Fixtures.jpeg("live-\(tag).jpg", Fixtures.picture(CGSize(width: 640, height: 480)) {
            $0.setFillColor(CGColor(srgbRed: 0.5, green: 0.5, blue: 0.5, alpha: 1)); $0.fill(CGRect(x: 0, y: 0, width: 640, height: 480))
        }, orientation: 6, contentID: tag)
        let movie = try await Fixtures.movie("live-\(tag).mov", size: CGSize(width: 320, height: 240),
            transform: CGAffineTransform(a: 0, b: 1, c: -1, d: 0, tx: 240, ty: 0), tint: CGColor(srgbRed: 0, green: 1, blue: 0, alpha: 1), contentID: tag)
        return (try await create([(.photo, still), (.pairedVideo, movie)]), still, movie)
    }

    /// The shipped web app in a WKWebView renders a Live Photo's still and clip, and that output goes into Photos.
    private func appCase() async throws {
        let (id, still, movie) = try await livePhoto()
        let out = try await WebApp().edit(assetIdentifier: id, still: still, movie: movie, note: note)
        note("web app: \(out.info)")
        let stillURL = Fixtures.dir.appendingPathComponent("app.jpg"), clipURL = Fixtures.dir.appendingPathComponent("app.mp4")
        try out.still.write(to: stillURL)
        try out.clip.write(to: clipURL)
        let error = await withCheckedContinuation { done in
            PhotosEditSaver.save(assetIdentifier: id, still: stillURL, clip: clipURL, recipe: out.recipe) { done.resume(returning: $0) }
        }
        expect(error == nil, "save \(error.map { "\($0 as NSError)" } ?? "")")
        let a = asset(id), list = resources(id)
        expect(a.mediaSubtypes.contains(.photoLive) && a.pixelWidth == 240 && a.pixelHeight == 320, "cropped Live Photo \(a.pixelWidth)x\(a.pixelHeight), expected 240x320")
        guard let moving = list.first(where: { $0.type == .fullSizePairedVideo }) else { expect(false, "edited clip exists"); return }
        // The clip is stored sideways: its green corner shows top right, inside the quarter the web app crops to.
        let levels = try await clipLevels(export(moving), markX: 0.9), before = try await clipLevels(movie)
        note("clip levels \(before) -> \(levels)")
        for (i, frame) in levels.enumerated() {
            expect(frame.middle.g > before[i].middle.g + 10, "frame \(i) carries the edit")
            expect(frame.mark.g > 150 && frame.mark.r < 120, "frame \(i) is cropped and upright \(frame.mark)")
        }
        expect(levels[0].middle.g < levels[1].middle.g && levels[1].middle.g < levels[2].middle.g, "motion runs in order")
    }

    // MARK: shared flow

    private func saveAndRevert(_ id: String, edited: CGSize, clip: URL? = nil) async throws {
        let live = clip != nil
        let first = await save(id, still: try render(edited), clip: clip)
        expect(first == nil, "save \(first.map { "\($0 as NSError)" } ?? "")")
        if first != nil { return }
        try await checkEdit(id, edited: edited, live: live)

        // Saving again must start from the original, not stack on the previous render.
        let second = await save(id, still: try render(edited), clip: clip)
        expect(second == nil, "save again \(second.map { "\($0 as NSError)" } ?? "")")
        try await checkEdit(id, edited: edited, live: live)

        try await PHPhotoLibrary.shared().performChanges { PHAssetChangeRequest(for: self.asset(id)).revertAssetContentToOriginal() }
        let after = resources(id)
        expect(!after.contains { $0.type == .fullSizePhoto || $0.type == .fullSizePairedVideo || $0.type == .adjustmentData }, "revert removes the edit: \(describe(after))")
        expect(asset(id).mediaSubtypes.contains(.photoLive) == live, "revert keeps the photo's kind")
    }

    private func checkEdit(_ id: String, edited: CGSize, live: Bool) async throws {
        let list = resources(id), a = asset(id)
        note("resources: \(describe(list))")
        expect(list.contains { $0.type == .photo } && list.contains { $0.type == .fullSizePhoto }, "original and edit are both kept")
        expect(a.pixelWidth == Int(edited.width) && a.pixelHeight == Int(edited.height), "edited size \(a.pixelWidth)x\(a.pixelHeight), expected \(Int(edited.width))x\(Int(edited.height))")
        let url = try await export(list.first { $0.type == .fullSizePhoto }!)
        let picture = CIImage(contentsOf: url, options: [.applyOrientationProperty: true])!
        expect(picture.extent.size == edited, "edited file is upright at \(picture.extent.size)")
        let corner = color(picture, x: 0.1, y: 0.9), rest = color(picture, x: 0.7, y: 0.3)
        expect(corner.b > 200 && corner.r < 60, "blue corner is top left \(corner)")
        expect(rest.r > 200 && rest.b < 60, "edit pixels are shown \(rest)")
        let input = await withCheckedContinuation { done in PhotosEditSaver.requestInput(for: a) { done.resume(returning: $0) } }
        expect(input?.adjustmentData?.data == recipe, "recipe reads back")
        guard live else { return }
        expect(a.mediaSubtypes.contains(.photoLive), "still a Live Photo")
        expect(list.contains { $0.type == .pairedVideo }, "original clip is kept")
        guard let moving = list.first(where: { $0.type == .fullSizePairedVideo }) else { expect(false, "edited clip exists"); return }
        let movie = try await export(moving)
        for (n, frame) in try await clipLevels(movie).enumerated() {
            let i = Self.sampled[n]
            expect(abs(frame.middle.g - (40 + i * 6)) < 14, "clip frame \(i) is the edited one: \(frame.middle), expected \(40 + i * 6)")
            expect(frame.mark.r > 180 && frame.mark.g < 80, "clip frame \(i) is upright \(frame.mark)")
            expect(abs(frame.shape - edited.width / edited.height) < 0.02, "clip frame \(i) has the still's shape")
        }
        let length = try await AVURLAsset(url: movie).load(.duration).seconds
        expect(abs(length - 2) < 0.15, "clip length \(length)")
    }

    // MARK: helpers

    private static let sampled = [3, 15, 27]

    /// Colours at the top-left marker and the middle, for three moments of a fixture-length clip.
    private func clipLevels(_ url: URL, markX: CGFloat = 0.1) async throws -> [(middle: (r: Int, g: Int, b: Int), mark: (r: Int, g: Int, b: Int), shape: CGFloat)] {
        let generator = AVAssetImageGenerator(asset: AVURLAsset(url: url))
        generator.appliesPreferredTrackTransform = true
        generator.requestedTimeToleranceBefore = .zero
        generator.requestedTimeToleranceAfter = .zero
        return try Self.sampled.map { i in
            let frame = CIImage(cgImage: try generator.copyCGImage(at: CMTime(value: CMTimeValue(i * 2 + 1), timescale: Fixtures.clipFPS * 2), actualTime: nil))
            return (color(frame, x: 0.6, y: 0.4), color(frame, x: markX, y: 0.9), frame.extent.width / frame.extent.height)
        }
    }

    private func isRaw(_ r: PHAssetResource) -> Bool { UTType(r.uniformTypeIdentifier)?.conforms(to: .rawImage) == true }

    private func original(_ name: String) throws -> URL {
        try Fixtures.jpeg(name, Fixtures.picture(CGSize(width: 600, height: 400)) {
            $0.setFillColor(CGColor(srgbRed: 0.5, green: 0.5, blue: 0.5, alpha: 1)); $0.fill(CGRect(x: 0, y: 0, width: 600, height: 400))
        })
    }

    /// A red picture with a blue top-left corner.
    private func render(_ size: CGSize) throws -> URL {
        try Fixtures.jpeg("render-\(UUID().uuidString).jpg", Fixtures.picture(size) {
            $0.setFillColor(CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1)); $0.fill(CGRect(origin: .zero, size: size))
            $0.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1)); $0.fill(CGRect(x: 0, y: size.height * 0.75, width: size.width * 0.25, height: size.height * 0.25))
        })
    }

    private func save(_ id: String, still: URL, clip: URL?) async -> Error? {
        await withCheckedContinuation { done in
            PhotosEditSaver.save(assetIdentifier: id, still: still, clip: clip, recipe: recipe) { done.resume(returning: $0) }
        }
    }

    private func create(_ files: [(PHAssetResourceType, URL)]) async throws -> String {
        var id = ""
        try await PHPhotoLibrary.shared().performChanges {
            let request = PHAssetCreationRequest.forAsset()
            for (type, url) in files { request.addResource(with: type, fileURL: url, options: nil) }
            id = request.placeholderForCreatedAsset!.localIdentifier
        }
        return id
    }

    private func asset(_ id: String) -> PHAsset { PHAsset.fetchAssets(withLocalIdentifiers: [id], options: nil).firstObject! }
    private func resources(_ id: String) -> [PHAssetResource] { PHAssetResource.assetResources(for: asset(id)) }
    private func describe(_ list: [PHAssetResource]) -> String { list.map { "\($0.type.rawValue):\($0.uniformTypeIdentifier)" }.joined(separator: ", ") }

    private func export(_ resource: PHAssetResource) async throws -> URL {
        let url = Fixtures.dir.appendingPathComponent(UUID().uuidString + "-" + resource.originalFilename)
        try await PHAssetResourceManager.default().writeData(for: resource, toFile: url, options: nil)
        return url
    }

    /// x and y run from the bottom left, 0...1.
    private func color(_ image: CIImage, x: CGFloat, y: CGFloat) -> (r: Int, g: Int, b: Int) {
        var px = [UInt8](repeating: 0, count: 4)
        let e = image.extent
        ci.render(image, toBitmap: &px, rowBytes: 4, bounds: CGRect(x: (e.minX + e.width * x).rounded(), y: (e.minY + e.height * y).rounded(), width: 1, height: 1),
                  format: .RGBA8, colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!)
        return (Int(px[0]), Int(px[1]), Int(px[2]))
    }
}
