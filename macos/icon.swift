import AppKit

let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
for size in [16, 32, 128, 256, 512] {
    for scale in 1...2 {
        let pixels = size * scale
        let ctx = CGContext(data: nil, width: pixels, height: pixels, bitsPerComponent: 8,
                            bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        ctx.scaleBy(x: CGFloat(pixels) / 100, y: CGFloat(pixels) / 100)
        ctx.setFillColor(red: 23/255, green: 24/255, blue: 30/255, alpha: 1)
        ctx.addPath(CGPath(roundedRect: CGRect(x: 9, y: 9, width: 82, height: 82),
                           cornerWidth: 18, cornerHeight: 18, transform: nil))
        ctx.fillPath()
        ctx.setStrokeColor(red: 1, green: 105/255, blue: 61/255, alpha: 1)
        ctx.setLineWidth(6)
        ctx.setLineJoin(.round)
        ctx.setLineCap(.round)
        ctx.addLines(between: [CGPoint(x: 28, y: 32), CGPoint(x: 54, y: 50), CGPoint(x: 28, y: 68)])
        ctx.closePath()
        ctx.move(to: CGPoint(x: 58, y: 38))
        ctx.addQuadCurve(to: CGPoint(x: 58, y: 62), control: CGPoint(x: 68, y: 50))
        ctx.move(to: CGPoint(x: 66, y: 31))
        ctx.addQuadCurve(to: CGPoint(x: 66, y: 69), control: CGPoint(x: 82, y: 50))
        ctx.strokePath()
        let suffix = scale == 2 ? "@2x" : ""
        let name = "icon_\(size)x\(size)\(suffix).png"
        let bitmap = NSBitmapImageRep(cgImage: ctx.makeImage()!)
        try bitmap.representation(using: .png, properties: [:])!.write(to: directory.appendingPathComponent(name))
    }
}
