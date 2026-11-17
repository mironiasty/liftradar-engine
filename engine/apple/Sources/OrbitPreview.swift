import MetalKit
import SwiftUI

/// A scene with an orbit camera (a resort on its own, ResortLoader's), drawn live by the phone's GPU: one
/// finger turns the camera round and tips it, two move it over the land, a pinch comes closer. The core keeps
/// the camera (Scene's orbitTurn, orbitPan, orbitZoom); this only hands it the fingers, in points. A tap asks the
/// core what is under it (Scene's pick: a lift or a piste, or nothing) and tells `onPick` on the main thread.
struct OrbitPreview: UIViewRepresentable {
    let scene: Scene
    var onPick: ((Picked?) -> Void)?

    final class Coordinator: NSObject, UIGestureRecognizerDelegate {
        let scene: Scene
        var renderer: DayRenderer?
        var onPick: ((Picked?) -> Void)?
        private var lastPan = CGPoint.zero
        private var lastPinch: CGFloat = 1

        init(scene: Scene) { self.scene = scene }

        @objc func panned(_ g: UIPanGestureRecognizer) {
            guard let view = g.view else { return }
            let at = g.translation(in: view)
            if g.state == .began { lastPan = .zero }
            let (dx, dy) = (Double(at.x - lastPan.x), Double(at.y - lastPan.y))
            lastPan = at
            if g.numberOfTouches >= 2 {
                scene.orbitPan(dx: dx, dy: dy, height: Double(view.bounds.height))
            } else {
                scene.orbitTurn(dx: dx, dy: dy)
            }
        }

        @objc func tapped(_ g: UITapGestureRecognizer) {
            guard let view = g.view, let onPick else { return }
            let at = g.location(in: view)
            onPick(scene.pick(x: Double(at.x), y: Double(at.y), width: Double(view.bounds.width), height: Double(view.bounds.height)))
        }

        @objc func pinched(_ g: UIPinchGestureRecognizer) {
            if g.state == .began { lastPinch = 1 }
            scene.orbitZoom(scale: Double(g.scale / lastPinch))
            lastPinch = g.scale
        }

        // A pinch and a two-finger move at once.
        func gestureRecognizer(_: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith _: UIGestureRecognizer) -> Bool { true }
    }

    func makeCoordinator() -> Coordinator { Coordinator(scene: scene) }

    func makeUIView(context: Context) -> MTKView {
        let view = MTKView(frame: .zero, device: MTLCreateSystemDefaultDevice())
        view.colorPixelFormat = .bgra8Unorm
        view.preferredFramesPerSecond = 60
        if let device = view.device {
            context.coordinator.renderer = DayRenderer(scene: scene, device: device) { _ in }
        }
        view.delegate = context.coordinator.renderer
        let pan = UIPanGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.panned(_:)))
        pan.maximumNumberOfTouches = 2
        let pinch = UIPinchGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.pinched(_:)))
        let tap = UITapGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.tapped(_:)))
        context.coordinator.onPick = onPick
        for g in [pan, pinch, tap] as [UIGestureRecognizer] {
            g.delegate = context.coordinator
            view.addGestureRecognizer(g)
        }
        return view
    }

    func updateUIView(_ view: MTKView, context: Context) {
        context.coordinator.onPick = onPick
    }
}
