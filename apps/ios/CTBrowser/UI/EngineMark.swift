import UIKit

/// A search engine's own mark, drawn from the paths in EngineMarks.swift (Android `engine_*.xml`).
enum EngineMark {
    /// The mark on a `field` tile, as a site's icon on the new tab page.
    static func tile(_ engine: String, side: CGFloat) -> UIImage {
        UIGraphicsImageRenderer(size: CGSize(width: side, height: side)).image { context in
            draw(engine, tile: CGRect(x: 0, y: 0, width: side, height: side), field: Theme.color(.field), in: context.cgContext)
        }
    }

    static func draw(_ engine: String, tile: CGRect, field: UIColor, in context: CGContext) {
        field.setFill()
        UIBezierPath(roundedRect: tile, cornerRadius: tile.width * 0.32).fill()
        let mark = tile.insetBy(dx: tile.width * 0.23, dy: tile.width * 0.23)
        context.saveGState()
        context.translateBy(x: mark.minX, y: mark.minY)
        context.scaleBy(x: mark.width / 512, y: mark.height / 512)
        for (colour, d) in layers[engine] ?? [] {
            UIColor(red: CGFloat(colour >> 16) / 255, green: CGFloat(colour >> 8 & 255) / 255, blue: CGFloat(colour & 255) / 255, alpha: 1).setFill()
            context.addPath(path(d))
            context.fillPath(using: .evenOdd)
        }
        context.restoreGState()
    }

    /// Relative m, l, c and z with whole numbers, all tool/make_engine_icons.py writes.
    static func path(_ d: String) -> CGPath {
        let path = CGMutablePath()
        var command: Character = "m", digits = "", numbers: [Int] = []
        for c in d + " " {
            if c.isNumber { digits.append(c); continue }
            if let n = Int(digits) { numbers.append(n) }
            digits = c == "-" ? "-" : ""
            if numbers.count == (command == "c" ? 6 : 2) {
                let at = path.isEmpty ? .zero : path.currentPoint
                let p = stride(from: 0, to: numbers.count, by: 2).map { CGPoint(x: at.x + CGFloat(numbers[$0]), y: at.y + CGFloat(numbers[$0 + 1])) }
                switch command {
                case "m": path.move(to: p[0])
                case "l": path.addLine(to: p[0])
                default: path.addCurve(to: p[2], control1: p[0], control2: p[1])
                }
                numbers = []
            }
            if c == "z" { path.closeSubpath() } else if c.isLetter { command = c }
        }
        return path
    }
}
