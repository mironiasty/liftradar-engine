import MetalKit
import SwiftUI

/// A scene with an orbit camera (a resort on its own, ResortLoader's), drawn live by the phone's GPU, handled as
/// Apple's Maps handles its 3D map: one finger moves the land; two pinch closer or further and twist it round,
/// both round the point between them, and moved up or down together they tip the view; a double tap glides
/// closer there, a two-finger tap further. The core keeps the camera (Scene's orbit_* calls); this only hands it
/// the fingers, in points. A tap asks the core what is under it (Scene's pick: a lift or a piste, or nothing) and
/// tells `onPick` on the main thread (the core marks it in the scene till another tap, or `unpick`). The names
/// each frame has (Frame's labels: places', lifts', pistes', as `set_labels` says) are written over the land, and
/// over them the phone's dot where `set_you` says it is (Frame's you), as a map draws it.
/// With a mouse or a trackpad (an iPad's, or a Mac running the iPad app): a drag moves the land, a scroll (the wheel,
/// two fingers on the trackpad) zooms where the pointer is, the trackpad's pinch and twist as the fingers', and a
/// drag with ⌥ or the right button turns the view round and tips it. On a keyboard the arrows move the land, + and −
/// zoom, and ⌥ with the arrows turns and tips.
struct OrbitPreview: UIViewRepresentable {
    let scene: Scene
    /// Once the first frame is on screen, on the main thread: until then the GPU is still getting it ready.
    var onDrawn: (() -> Void)?
    var onPick: ((Picked?) -> Void)?
    /// When a finger starts moving the camera (a drag, a pinch or a twist; not a tap), on the main thread.
    var onMove: (() -> Void)?

    final class Coordinator: NSObject, UIGestureRecognizerDelegate {
        /// What two fingers are doing, once they've moved enough to tell: tipping the view (both up or down,
        /// side by side, as far apart as they were), or moving, pinching and twisting the map.
        enum Two { case undecided, tilt, move }

        let scene: Scene
        var renderer: DayRenderer?
        var onPick: ((Picked?) -> Void)?
        var onMove: (() -> Void)?
        private var lastPan = CGPoint.zero
        private var lastTouches = 0
        private var lastPinch: CGFloat = 1
        private var lastTwist: CGFloat = 0
        private var lastScroll = CGPoint.zero
        private var two = Two.undecided
        /// Where the two fingers were when they went down: what tells a tilt from the rest.
        private var twoStart: (a: CGPoint, b: CGPoint)?

        init(scene: Scene) { self.scene = scene }

        @objc func panned(_ g: UIPanGestureRecognizer) {
            guard let view = g.view else { return }
            let at = g.translation(in: view)
            if g.state == .ended || g.state == .cancelled {
                lastTouches = 0
                two = .undecided
                twoStart = nil
                return
            }
            // A finger more or less moves the fingers' middle: start again from where it now is, so the land
            // doesn't jump.
            if g.state == .began || g.numberOfTouches != lastTouches {
                lastPan = at
                lastTouches = g.numberOfTouches
                if g.numberOfTouches >= 2 {
                    two = .undecided
                    twoStart = (g.location(ofTouch: 0, in: view), g.location(ofTouch: 1, in: view))
                }
                return
            }
            let (dx, dy) = (Double(at.x - lastPan.x), Double(at.y - lastPan.y))
            lastPan = at
            let height = Double(view.bounds.height)
            guard g.numberOfTouches >= 2 else {
                // A pointer's drag with ⌥ held, or with the right button, turns and tips the view rather than
                // moving the land.
                if g.modifierFlags.contains(.alternate) || g.buttonMask.contains(.secondary) {
                    scene.orbitTurn(dx: dx, dy: dy)
                } else {
                    scene.orbitPan(dx: dx, dy: dy, height: height)
                }
                return
            }
            if two == .undecided, let start = twoStart {
                let (a, b) = (g.location(ofTouch: 0, in: view), g.location(ofTouch: 1, in: view))
                let moved = CGPoint(x: (a.x + b.x - start.a.x - start.b.x) / 2, y: (a.y + b.y - start.a.y - start.b.y) / 2)
                if hypot(moved.x, moved.y) > 10 {
                    let apart = hypot(start.a.x - start.b.x, start.a.y - start.b.y)
                    let nowApart = hypot(a.x - b.x, a.y - b.y)
                    let sideBySide = abs(start.a.y - start.b.y) < abs(start.a.x - start.b.x)
                    two = abs(moved.y) > 2 * abs(moved.x) && abs(nowApart - apart) < apart * 0.15 && sideBySide ? .tilt : .move
                }
            }
            switch two {
            case .tilt: scene.orbitTilt(dy: dy)
            case .move: scene.orbitPan(dx: dx, dy: dy, height: height)
            case .undecided: break
            }
        }

        /// The wheel's or the trackpad's scroll, as a pan of the content: down (the land pulled toward you) closer,
        /// up further, round the pointer.
        @objc func scrolled(_ g: UIPanGestureRecognizer) {
            guard let view = g.view else { return }
            let at = g.translation(in: view)
            if g.state == .began { lastScroll = at; return }
            let dy = Double(at.y - lastScroll.y)
            lastScroll = at
            let p = g.location(in: view)
            scene.orbitZoomAt(scale: exp(dy * 0.006), x: Double(p.x), y: Double(p.y), width: Double(view.bounds.width), height: Double(view.bounds.height))
        }

        @objc func pinched(_ g: UIPinchGestureRecognizer) {
            guard let view = g.view else { return }
            if g.state == .began { lastPinch = 1 }
            let scale = Double(g.scale / lastPinch)
            lastPinch = g.scale
            // Not with one finger left (its middle jumps to that finger); a trackpad's pinch has no touches.
            guard two != .tilt, g.numberOfTouches != 1 else { return }
            let at = g.location(in: view)
            scene.orbitZoomAt(scale: scale, x: Double(at.x), y: Double(at.y), width: Double(view.bounds.width), height: Double(view.bounds.height))
        }

        @objc func twisted(_ g: UIRotationGestureRecognizer) {
            guard let view = g.view else { return }
            if g.state == .began { lastTwist = 0 }
            let turn = Double(g.rotation - lastTwist)
            lastTwist = g.rotation
            guard two != .tilt, g.numberOfTouches != 1 else { return }
            let at = g.location(in: view)
            scene.orbitRotateAt(radians: turn, x: Double(at.x), y: Double(at.y), width: Double(view.bounds.width), height: Double(view.bounds.height))
        }

        @objc func tapped(_ g: UITapGestureRecognizer) {
            guard let view = g.view, let onPick else { return }
            let at = g.location(in: view)
            onPick(scene.pick(x: Double(at.x), y: Double(at.y), width: Double(view.bounds.width), height: Double(view.bounds.height)))
        }

        @objc func doubleTapped(_ g: UITapGestureRecognizer) {
            guard let view = g.view else { return }
            let at = g.location(in: view)
            scene.orbitZoomGlide(scale: 2, x: Double(at.x), y: Double(at.y), width: Double(view.bounds.width), height: Double(view.bounds.height))
        }

        @objc func twoFingerTapped(_ g: UITapGestureRecognizer) {
            guard let view = g.view else { return }
            let at = g.location(in: view)
            scene.orbitZoomGlide(scale: 0.5, x: Double(at.x), y: Double(at.y), width: Double(view.bounds.width), height: Double(view.bounds.height))
        }

        /// A finger on the map: back to the full rate at once, rather than at the still view's next frame.
        @objc func touched(_ g: UIGestureRecognizer) {
            (g.view as? MTKView)?.preferredFramesPerSecond = OrbitPreview.movingFps
            if g.state == .began, !(g is UITapGestureRecognizer) { onMove?() }
        }

        // Moving, pinching and twisting at once.
        func gestureRecognizer(_: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith _: UIGestureRecognizer) -> Bool { true }
    }

    func makeCoordinator() -> Coordinator { Coordinator(scene: scene) }

    /// Frames a second while the camera moves, and while it stands still (as the web's resort view).
    static let movingFps = 60
    static let stillFps = 20

    func makeUIView(context: Context) -> MTKView {
        let view = KeyedMTKView(frame: .zero, device: MTLCreateSystemDefaultDevice())
        view.scene = scene
        view.colorPixelFormat = .bgra8Unorm
        view.preferredFramesPerSecond = Self.movingFps
        view.isMultipleTouchEnabled = true
        let c = context.coordinator
        let names = MapLabelsView(frame: view.bounds)
        names.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(names)
        if let device = view.device {
            var drawn = false
            let onDrawn = onDrawn
            c.renderer = DayRenderer(scene: scene, device: device) { [weak names, weak view] f in
                // While the camera stands still only the chairs go round: stillFps is smooth enough for them
                // (Frame's still), till a finger or a glide moves it.
                let fps = f.still ? Self.stillFps : Self.movingFps
                if let view, view.preferredFramesPerSecond != fps {
                    if Thread.isMainThread { view.preferredFramesPerSecond = fps } else { DispatchQueue.main.async { view.preferredFramesPerSecond = fps } }
                }
                let (labels, you, end) = (f.labels, f.you, f.routeEnd)
                if Thread.isMainThread {
                    names?.labels = labels
                    names?.you = you
                    names?.routeEnd = end
                } else {
                    DispatchQueue.main.async {
                        names?.labels = labels
                        names?.you = you
                        names?.routeEnd = end
                    }
                }
                guard !drawn else { return }
                drawn = true
                DispatchQueue.main.async { onDrawn?() }
            }
        }
        view.delegate = c.renderer
        c.onPick = onPick
        c.onMove = onMove
        view.onMove = onMove
        let pan = UIPanGestureRecognizer(target: c, action: #selector(Coordinator.panned(_:)))
        pan.maximumNumberOfTouches = 2
        let pinch = UIPinchGestureRecognizer(target: c, action: #selector(Coordinator.pinched(_:)))
        let twist = UIRotationGestureRecognizer(target: c, action: #selector(Coordinator.twisted(_:)))
        let double = UITapGestureRecognizer(target: c, action: #selector(Coordinator.doubleTapped(_:)))
        double.numberOfTapsRequired = 2
        let twoFingers = UITapGestureRecognizer(target: c, action: #selector(Coordinator.twoFingerTapped(_:)))
        twoFingers.numberOfTouchesRequired = 2
        let tap = UITapGestureRecognizer(target: c, action: #selector(Coordinator.tapped(_:)))
        // A tap is a pick only once it isn't the first of a double tap.
        tap.require(toFail: double)
        // A pointer's scroll alone (no touches).
        let scroll = UIPanGestureRecognizer(target: c, action: #selector(Coordinator.scrolled(_:)))
        scroll.allowedScrollTypesMask = .all
        scroll.allowedTouchTypes = []
        for g in [pan, pinch, twist, double, twoFingers, tap, scroll] as [UIGestureRecognizer] {
            g.delegate = c
            g.addTarget(c, action: #selector(Coordinator.touched(_:)))
            view.addGestureRecognizer(g)
        }
        return view
    }

    func updateUIView(_ view: MTKView, context: Context) {
        context.coordinator.onPick = onPick
        context.coordinator.onMove = onMove
        (view as? KeyedMTKView)?.onMove = onMove
    }
}

/// The 3D view taking a keyboard's keys while it is on screen (an iPad's keyboard, a Mac's): the arrows move the
/// land, + (or =) and − zoom round the middle, and ⌥ with the arrows turns the view round and tips it. A held key
/// repeats.
final class KeyedMTKView: MTKView {
    var scene: Scene?
    var onMove: (() -> Void)?

    override var canBecomeFirstResponder: Bool { true }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil { becomeFirstResponder() }
    }

    private static let arrows = [UIKeyCommand.inputLeftArrow, UIKeyCommand.inputRightArrow, UIKeyCommand.inputUpArrow, UIKeyCommand.inputDownArrow]

    override var keyCommands: [UIKeyCommand]? {
        let action = #selector(key(_:))
        var commands = Self.arrows.flatMap { arrow in
            [UIKeyCommand(input: arrow, modifierFlags: [], action: action), UIKeyCommand(input: arrow, modifierFlags: .alternate, action: action)]
        }
        commands += ["+", "=", "-"].map { UIKeyCommand(input: $0, modifierFlags: [], action: action) }
        commands += ["+", "="].map { UIKeyCommand(input: $0, modifierFlags: .shift, action: action) }
        // Before the system's own use of the arrows (a scroll view's, focus).
        for c in commands { c.wantsPriorityOverSystemBehavior = true }
        return commands
    }

    @objc private func key(_ command: UIKeyCommand) {
        guard let scene, let input = command.input else { return }
        let (w, h) = (Double(bounds.width), Double(bounds.height))
        // A step: the land moved by a tenth of the view's height, turned by about 6° (orbit_turn's 0.005 a
        // point), tipped by about 3°.
        let step = h / 10
        let (x, y): (Double, Double) = switch input {
        case UIKeyCommand.inputLeftArrow: (1, 0)
        case UIKeyCommand.inputRightArrow: (-1, 0)
        case UIKeyCommand.inputUpArrow: (0, 1)
        case UIKeyCommand.inputDownArrow: (0, -1)
        default: (0, 0)
        }
        preferredFramesPerSecond = OrbitPreview.movingFps
        switch input {
        case "+", "=":
            scene.orbitZoomGlide(scale: 1.5, x: w / 2, y: h / 2, width: w, height: h)
        case "-":
            scene.orbitZoomGlide(scale: 1 / 1.5, x: w / 2, y: h / 2, width: w, height: h)
        default:
            if command.modifierFlags.contains(.alternate) {
                scene.orbitTurn(dx: -x * 20, dy: -y * 12)
            } else {
                scene.orbitPan(dx: x * step, dy: y * step, height: h)
            }
        }
        onMove?()
    }
}

/// The names over the land (Frame's labels), each in a pale pill centred where the core says: a place's (larger
/// for a village or bigger), a lift's after a small gondola, a piste's after a dot in its colour on the signs (as
/// liftradar.eu's 3D page writes them). Under them each lift station's status where the core gives one (labels of
/// kind `.station`, first in the list): a green dot on a white edge, or a red ring with × on pale red, as on
/// liftradar's 2D map.
final class MapLabelsView: UIView {
    var labels: [ScreenLabel] = [] {
        didSet { if labels != oldValue { setNeedsDisplay() } }
    }

    /// The phone's place on the picture (Frame's you), its dot drawn over the names.
    var you: YouOnScreen? {
        didSet { if you != oldValue { setNeedsDisplay() } }
    }

    /// Where a shown way ends (Frame's routeEnd), its chequered flag drawn over the names, under the dot.
    var routeEnd: RouteEndOnScreen? {
        didSet { if routeEnd != oldValue { setNeedsDisplay() } }
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        backgroundColor = .clear
        isUserInteractionEnabled = false
        contentMode = .redraw
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    private static let ink = UIColor(red: 0x1A / 255, green: 0x1A / 255, blue: 0x1A / 255, alpha: 1)
    private static let pill = UIColor(white: 1, alpha: 0.82)
    /// A lift's mark and a piste's dot, and the gap after them.
    private static let mark: CGFloat = 13
    private static let dot: CGFloat = 8
    private static let gap: CGFloat = 4

    /// The pistes' colours on the signs (the site's).
    static func pisteColor(_ colour: String?) -> UIColor {
        let hex: UInt32 = switch colour {
        case "green": 0x2E9E3F
        case "blue": 0x1F6FD1
        case "red": 0xD62828
        case "orange": 0xEF8A00
        default: 0x111111
        }
        return UIColor(red: CGFloat(hex >> 16 & 255) / 255, green: CGFloat(hex >> 8 & 255) / 255, blue: CGFloat(hex & 255) / 255, alpha: 1)
    }

    override func draw(_: CGRect) {
        guard let context = UIGraphicsGetCurrentContext() else { return }
        for label in labels {
            if label.kind == .station {
                Self.drawStation(at: CGPoint(x: CGFloat(label.x), y: CGFloat(label.y)), open: label.open == true)
                continue
            }
            let place = label.kind == .place
            let font = place
                ? (label.major ? UIFont.systemFont(ofSize: 13, weight: .semibold) : UIFont.systemFont(ofSize: 11, weight: .medium))
                : UIFont.systemFont(ofSize: 11, weight: .semibold)
            let attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: Self.ink]
            let text = label.name as NSString
            let size = text.size(withAttributes: attributes)
            let before: CGFloat = switch label.kind {
            case .lift: Self.mark + Self.gap
            case .piste: Self.dot + Self.gap
            case .place, .station: 0
            }
            let lead: CGFloat = place ? 7 : 5
            let width = lead + before + size.width + 7
            let box = CGRect(x: CGFloat(label.x) - width / 2, y: CGFloat(label.y) - size.height / 2 - 2, width: width, height: size.height + 4)
            Self.pill.setFill()
            UIBezierPath(roundedRect: box, cornerRadius: box.height / 2).fill()
            switch label.kind {
            case .lift:
                Self.drawGondola(context, in: CGRect(x: box.minX + lead, y: box.midY - Self.mark / 2, width: Self.mark, height: Self.mark), color: Self.ink)
            case .piste:
                let ring = CGRect(x: box.minX + lead - 1, y: box.midY - Self.dot / 2 - 1, width: Self.dot + 2, height: Self.dot + 2)
                UIColor(white: 1, alpha: 0.9).setFill()
                UIBezierPath(ovalIn: ring).fill()
                Self.pisteColor(label.colour).setFill()
                UIBezierPath(ovalIn: ring.insetBy(dx: 1, dy: 1)).fill()
            case .place, .station:
                break
            }
            text.draw(at: CGPoint(x: box.minX + lead + before, y: box.minY + 2), withAttributes: attributes)
        }
        if let routeEnd, routeEnd.inView { Self.drawFlag(routeEnd) }
        if let you, you.onLand, you.inView { Self.drawYou(you, in: bounds) }
    }

    private static let flagInk = UIColor(red: 0x11 / 255, green: 0x11 / 255, blue: 0x11 / 255, alpha: 1)

    /// Where the shown way ends (its lift's bottom station), a chequered flag on a pole standing there, as a race's
    /// finish; faded behind a hill. As Android's RouteFlag.
    private static func drawFlag(_ end: RouteEndOnScreen) {
        let alpha: CGFloat = end.hidden ? 0.45 : 1
        let foot = CGPoint(x: CGFloat(end.x), y: CGFloat(end.y))
        let (pole, w, h): (CGFloat, CGFloat, CGFloat) = (34, 26, 18)
        let top = CGPoint(x: foot.x, y: foot.y - pole)
        let (cols, rows) = (4, 3)
        let (cw, ch) = (w / CGFloat(cols), h / CGFloat(rows))
        UIColor(white: 0, alpha: 0.35 * 0.25 * alpha).setFill()
        UIBezierPath(ovalIn: CGRect(x: foot.x - 7, y: foot.y - 2.5, width: 14, height: 5)).fill()
        // The flag: a white edge round it, then the squares.
        let edge: CGFloat = 1.5
        UIColor(white: 1, alpha: alpha).setFill()
        UIRectFill(CGRect(x: top.x - edge, y: top.y - edge, width: w + 2 * edge, height: h + 2 * edge))
        for r in 0..<rows {
            for c in 0..<cols {
                ((r + c) % 2 == 0 ? flagInk : UIColor.white).withAlphaComponent(alpha).setFill()
                UIRectFill(CGRect(x: top.x + CGFloat(c) * cw, y: top.y + CGFloat(r) * ch, width: cw, height: ch))
            }
        }
        flagInk.withAlphaComponent(alpha).setStroke()
        let frame = UIBezierPath(rect: CGRect(x: top.x, y: top.y, width: w, height: h))
        frame.lineWidth = 1
        frame.stroke()
        // The pole, white-edged so it shows on dark rock and on snow.
        for (color, width) in [(UIColor.white, CGFloat(5)), (flagInk, CGFloat(2.5))] {
            let line = UIBezierPath()
            line.move(to: foot)
            line.addLine(to: CGPoint(x: top.x, y: top.y - 2))
            line.lineWidth = width
            line.lineCapStyle = .round
            color.withAlphaComponent(alpha).setStroke()
            line.stroke()
        }
    }

    /// The phone's dot's blue, as the 2D map's.
    private static let youBlue = UIColor(red: 0x1A / 255, green: 0x73 / 255, blue: 0xE8 / 255, alpha: 1)

    /// The phone's dot: blue on a white edge, in a pale blue ring as wide as its location may be off, as a map draws
    /// it; faded behind a hill.
    private static func drawYou(_ you: YouOnScreen, in bounds: CGRect) {
        let c = CGPoint(x: CGFloat(you.x), y: CGFloat(you.y))
        let circle = { (radius: CGFloat) in UIBezierPath(ovalIn: CGRect(x: c.x - radius, y: c.y - radius, width: 2 * radius, height: 2 * radius)) }
        let (dot, edge): (CGFloat, CGFloat) = (6, 2.5)
        let alpha: CGFloat = you.hidden ? 0.45 : 1
        let ring = min(CGFloat(you.radius), max(bounds.width, bounds.height))
        if ring > dot + edge {
            youBlue.withAlphaComponent(0.15 * alpha).setFill()
            circle(ring).fill()
            youBlue.withAlphaComponent(0.35 * alpha).setStroke()
            circle(ring).stroke()
        }
        UIColor(white: 0, alpha: 0.25 * alpha).setFill()
        circle(dot + edge + 1).fill()
        UIColor(white: 1, alpha: alpha).setFill()
        circle(dot + edge).fill()
        youBlue.withAlphaComponent(alpha).setFill()
        circle(dot).fill()
    }

    /// liftradar's 2D map's station colours (its ski style's station-open, station-closed, station-closed-fill).
    private static let stationOpen = UIColor(red: 0x15 / 255, green: 0x80 / 255, blue: 0x3D / 255, alpha: 1)
    private static let stationClosed = UIColor(red: 0xB9 / 255, green: 0x1C / 255, blue: 0x1C / 255, alpha: 1)
    private static let stationClosedFill = UIColor(red: 0xFE / 255, green: 0xE2 / 255, blue: 0xE2 / 255, alpha: 1)

    /// A station's status mark, 12 points across, centred at `c`.
    private static func drawStation(at c: CGPoint, open: Bool) {
        let r: CGFloat = 5
        let edge: CGFloat = 2
        let circle = { (radius: CGFloat) in UIBezierPath(ovalIn: CGRect(x: c.x - radius, y: c.y - radius, width: 2 * radius, height: 2 * radius)) }
        if open {
            UIColor(white: 0, alpha: 0.25).setFill()
            circle(r + edge / 2 + 0.5).fill()
            UIColor.white.setFill()
            circle(r + edge / 2).fill()
            stationOpen.setFill()
            circle(r - edge / 2).fill()
        } else {
            stationClosedFill.setFill()
            circle(r).fill()
            stationClosed.setStroke()
            let ring = circle(r)
            ring.lineWidth = edge
            ring.stroke()
            let cross = UIBezierPath()
            cross.move(to: CGPoint(x: c.x - 2, y: c.y - 2))
            cross.addLine(to: CGPoint(x: c.x + 2, y: c.y + 2))
            cross.move(to: CGPoint(x: c.x + 2, y: c.y - 2))
            cross.addLine(to: CGPoint(x: c.x - 2, y: c.y + 2))
            cross.lineWidth = 1.6
            cross.lineCapStyle = .round
            cross.stroke()
        }
    }

    /// The small gondola before a lift's name, as the site's (a 24-unit drawing): its cable, hanger, cabin and window.
    private static func drawGondola(_ context: CGContext, in rect: CGRect, color: UIColor = .black) {
        context.saveGState()
        context.translateBy(x: rect.minX, y: rect.minY)
        context.scaleBy(x: rect.width / 24, y: rect.height / 24)
        color.setStroke()
        color.setFill()
        let lines = UIBezierPath()
        lines.move(to: CGPoint(x: 2, y: 6))
        lines.addLine(to: CGPoint(x: 22, y: 3))
        lines.move(to: CGPoint(x: 12, y: 4.5))
        lines.addLine(to: CGPoint(x: 12, y: 8))
        lines.append(UIBezierPath(roundedRect: CGRect(x: 6.5, y: 8, width: 11, height: 12), cornerRadius: 2.5))
        lines.lineWidth = 2
        lines.lineCapStyle = .round
        lines.stroke()
        UIBezierPath(rect: CGRect(x: 9.3, y: 10.8, width: 5.4, height: 3.4)).fill()
        context.restoreGState()
    }
}
