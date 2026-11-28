// Draws the Ceibo app icon (dark rounded square + red record dot) into an .iconset folder.
// Usage: swiftc scripts/make-icon.swift -o /tmp/make-icon && /tmp/make-icon <out.iconset>
import AppKit

func render(_ px: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                               colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let s = CGFloat(px)
    let inset = s * 0.08
    let body = NSRect(x: inset, y: inset, width: s - 2 * inset, height: s - 2 * inset)
    let path = NSBezierPath(roundedRect: body, xRadius: s * 0.22, yRadius: s * 0.22)
    NSGradient(colors: [NSColor(white: 0.20, alpha: 1), NSColor(white: 0.07, alpha: 1)])!.draw(in: path, angle: -90)
    let d = s * 0.42
    let dot = NSRect(x: (s - d) / 2, y: (s - d) / 2, width: d, height: d)
    NSColor(calibratedRed: 0.86, green: 0.16, blue: 0.12, alpha: 1).setFill()
    NSBezierPath(ovalIn: dot).fill()
    NSColor(white: 1, alpha: 0.9).setStroke()
    let ring = NSBezierPath(ovalIn: dot.insetBy(dx: -s * 0.05, dy: -s * 0.05))
    ring.lineWidth = s * 0.025
    ring.stroke()
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

let out = CommandLine.arguments.dropFirst().first ?? "AppIcon.iconset"
try FileManager.default.createDirectory(atPath: out, withIntermediateDirectories: true)
for base in [16, 32, 128, 256, 512] {
    try render(base).write(to: URL(fileURLWithPath: "\(out)/icon_\(base)x\(base).png"))
    try render(base * 2).write(to: URL(fileURLWithPath: "\(out)/icon_\(base)x\(base)@2x.png"))
}
