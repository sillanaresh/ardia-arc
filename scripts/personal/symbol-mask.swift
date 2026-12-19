import AppKit
import Foundation

let args = CommandLine.arguments
let name = args[1]
let point = CGFloat(Double(args[2])!)
let weight = NSFont.Weight(rawValue: CGFloat(Double(args[3])!))
let scale = CGFloat(Double(args[4])!)
let fit = CGFloat(Double(args[5])!)
guard let base = NSImage(systemSymbolName: name, accessibilityDescription: nil),
      let image = base.withSymbolConfiguration(NSImage.SymbolConfiguration(pointSize: point, weight: weight)) else { exit(1) }
let natural = image.size
let glyph = NSSize(width: natural.width * min(fit, 1), height: natural.height * min(fit, 1))
let wide = max(1, Int(ceil(glyph.width * scale))), high = max(1, Int(ceil(glyph.height * scale)))
guard let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: wide, pixelsHigh: high, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0) else { exit(1) }
let cell = NSSize(width: CGFloat(wide) / scale, height: CGFloat(high) / scale)
rep.size = cell
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
image.draw(in: NSRect(x: 0, y: cell.height - glyph.height, width: glyph.width, height: glyph.height))
NSGraphicsContext.current?.flushGraphics()
NSGraphicsContext.restoreGraphicsState()
var out = Data()
var w32 = UInt32(wide), h32 = UInt32(high)
var gw = Double(glyph.width), gh = Double(glyph.height)
withUnsafeBytes(of: &w32) { out.append(contentsOf: $0) }
withUnsafeBytes(of: &h32) { out.append(contentsOf: $0) }
withUnsafeBytes(of: &gw) { out.append(contentsOf: $0) }
withUnsafeBytes(of: &gh) { out.append(contentsOf: $0) }
let data = rep.bitmapData!
let row = rep.bytesPerRow
for y in 0..<high { for x in 0..<wide { out.append(data[y * row + x * 4 + 3]) } }
FileHandle.standardOutput.write(out)
