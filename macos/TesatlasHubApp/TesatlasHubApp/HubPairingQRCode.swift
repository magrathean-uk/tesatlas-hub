// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import CoreImage

/// The scannable form of a pairing link. The link carries the one-time secret, so the
/// image is made only for the panel that shows it, is held by that panel alone and is
/// dropped with the link. Nothing here logs or writes it.
enum HubPairingQRCode {
    /// The blank border the QR specification asks for on every side, in modules.
    static let quietZoneModules = 4

    /// Black modules on white with the quiet zone, error correction M, drawn at whole
    /// pixels per module with no smoothing so the edges stay sharp at any display scale.
    /// The image is about `maximumSide` points square (never smaller than one point per
    /// module). Nil when the link is empty or the code cannot be made.
    static func image(for link: String, maximumSide: CGFloat = 192) -> NSImage? {
        guard !link.isEmpty,
              let message = link.data(using: .utf8),
              let filter = CIFilter(name: "CIQRCodeGenerator") else { return nil }
        filter.setValue(message, forKey: "inputMessage")
        filter.setValue("M", forKey: "inputCorrectionLevel")
        guard let generated = filter.outputImage else { return nil }
        let context = CIContext(options: [.useSoftwareRenderer: true])
        guard let modules = context.createCGImage(generated, from: generated.extent),
              modules.width == modules.height, modules.width > 0 else { return nil }

        let total = modules.width + 2 * quietZoneModules
        let pointsPerModule = max(1, Int(maximumSide) / total)
        let pixelsPerModule = pointsPerModule * 2
        let side = total * pixelsPerModule
        guard let canvas = CGContext(data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0,
                                     space: CGColorSpaceCreateDeviceGray(),
                                     bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return nil }
        canvas.setFillColor(gray: 1, alpha: 1)
        canvas.fill(CGRect(x: 0, y: 0, width: side, height: side))
        canvas.interpolationQuality = .none
        canvas.draw(modules, in: CGRect(x: quietZoneModules * pixelsPerModule,
                                        y: quietZoneModules * pixelsPerModule,
                                        width: modules.width * pixelsPerModule,
                                        height: modules.height * pixelsPerModule))
        guard let picture = canvas.makeImage() else { return nil }
        return NSImage(cgImage: picture, size: NSSize(width: total * pointsPerModule, height: total * pointsPerModule))
    }
}
