import MetalKit
import SwiftUI

/// A scene with an orbit camera (a resort on its own, ResortLoader's), drawn live by the phone's GPU, handled as
/// Apple's Maps handles its 3D map: one finger moves the land; two pinch closer or further and twist it round,
/// both round the point between them, and moved up or down together they tip the view; a double tap glides
/// closer there, a two-finger tap further. The core keeps the camera (Scene's orbit_* calls); this only hands it
/// the fingers, in points. A tap asks the core what is under it (Scene's pick: a lift or a piste, or nothing) and
/// tells `onPick` on the main thread. The places' names each frame has (Frame's labels) are written over the land.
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
                scene.orbitPan(dx: dx, dy: dy, height: height)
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

        @objc func pinched(_ g: UIPinchGestureRecognizer) {
            guard let view = g.view else { return }
            if g.state == .began { lastPinch = 1 }
            let scale = Double(g.scale / lastPinch)
            lastPinch = g.scale
            guard two != .tilt, g.numberOfTouches >= 2 else { return }
            let at = g.location(in: view)
            scene.orbitZoomAt(scale: scale, x: Double(at.x), y: Double(at.y), width: Double(view.bounds.width), height: Double(view.bounds.height))
        }

        @objc func twisted(_ g: UIRotationGestureRecognizer) {
            guard let view = g.view else { return }
            if g.state == .began { lastTwist = 0 }
            let turn = Double(g.rotation - lastTwist)
            lastTwist = g.rotation
            guard two != .tilt, g.numberOfTouches >= 2 else { return }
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
        let view = MTKView(frame: .zero, device: MTLCreateSystemDefaultDevice())
        view.colorPixelFormat = .bgra8Unorm
        view.preferredFramesPerSecond = Self.movingFps
        view.isMultipleTouchEnabled = true
        let c = context.coordinator
        let names = PlaceLabelsView(frame: view.bounds)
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
                let labels = f.labels
                if Thread.isMainThread { names?.labels = labels } else { DispatchQueue.main.async { names?.labels = labels } }
                guard !drawn else { return }
                drawn = true
                DispatchQueue.main.async { onDrawn?() }
            }
        }
        view.delegate = c.renderer
        c.onPick = onPick
        c.onMove = onMove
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
        for g in [pan, pinch, twist, double, twoFingers, tap] as [UIGestureRecognizer] {
            g.delegate = c
            g.addTarget(c, action: #selector(Coordinator.touched(_:)))
            view.addGestureRecognizer(g)
        }
        return view
    }

    func updateUIView(_ view: MTKView, context: Context) {
        context.coordinator.onPick = onPick
        context.coordinator.onMove = onMove
    }
}

/// The places' names over the land (Frame's labels), each in a pale pill centred where the core says.
final class PlaceLabelsView: UIView {
    var labels: [ScreenLabel] = [] {
        didSet { if labels != oldValue { setNeedsDisplay() } }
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

    override func draw(_: CGRect) {
        for label in labels {
            let font = label.major ? UIFont.systemFont(ofSize: 13, weight: .semibold) : UIFont.systemFont(ofSize: 11, weight: .medium)
            let attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: Self.ink]
            let text = label.name as NSString
            let size = text.size(withAttributes: attributes)
            let box = CGRect(
                x: CGFloat(label.x) - size.width / 2 - 7, y: CGFloat(label.y) - size.height / 2 - 2,
                width: size.width + 14, height: size.height + 4
            )
            Self.pill.setFill()
            UIBezierPath(roundedRect: box, cornerRadius: box.height / 2).fill()
            text.draw(at: CGPoint(x: box.minX + 7, y: box.minY + 2), withAttributes: attributes)
        }
    }
}
