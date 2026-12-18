import AppKit
import WebKit

let arguments = CommandLine.arguments
let side = CGFloat(Double(arguments[1])!)
let jobs = stride(from: 2, to: arguments.count - 1, by: 2).map { (arguments[$0], arguments[$0 + 1]) }

final class Renderer: NSObject, WKNavigationDelegate {
    var left: [(String, String)]
    let view: WKWebView
    init(_ jobs: [(String, String)]) {
        left = jobs
        view = WKWebView(frame: NSRect(x: 0, y: 0, width: side, height: side))
        super.init()
        view.setValue(false, forKey: "drawsBackground")
        view.navigationDelegate = self
    }
    func next() {
        guard let job = left.first else { exit(0) }
        let svg = try! String(contentsOfFile: job.0, encoding: .utf8)
        view.loadHTMLString("<style>html,body{margin:0;background:transparent;overflow:hidden}svg{display:block;width:\(Int(side))px;height:\(Int(side))px}</style>\(svg)", baseURL: nil)
    }
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        let shot = WKSnapshotConfiguration()
        shot.snapshotWidth = NSNumber(value: Double(side) / Double(NSScreen.main?.backingScaleFactor ?? 1))
        shot.afterScreenUpdates = true
        webView.takeSnapshot(with: shot) { image, problem in
            guard let image, let tiff = image.tiffRepresentation, let bitmap = NSBitmapImageRep(data: tiff) else {
                print("failed", problem as Any)
                exit(1)
            }
            let job = self.left.removeFirst()
            try! bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: job.1))
            print(job.1, bitmap.pixelsWide, bitmap.pixelsHigh)
            self.next()
        }
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let renderer = Renderer(jobs)
renderer.next()
app.run()
