import Metal
import simd

/// A uniform struct of the generated shaders (Generated/GeneratedShaders.swift) as the floats the
/// shaders read: vectors and matrices written in at their offsets, the whole handed to set*Bytes.
protocol UniformFloats {
    var floats: [Float] { get set }
}

extension UniformFloats {
    func vector<V: SIMD>(_ at: Int) -> V where V.Scalar == Float {
        var v = V()
        for i in 0..<v.scalarCount { v[i] = floats[at + i] }
        return v
    }

    mutating func put<V: SIMD>(_ v: V, _ at: Int) where V.Scalar == Float {
        for i in 0..<v.scalarCount { floats[at + i] = v[i] }
    }

    func matrix(_ at: Int) -> simd_float4x4 {
        simd_float4x4(columns: (vector(at), vector(at + 4), vector(at + 8), vector(at + 12)))
    }

    mutating func put(_ m: simd_float4x4, _ at: Int) {
        put(m.columns.0, at)
        put(m.columns.1, at + 4)
        put(m.columns.2, at + 8)
        put(m.columns.3, at + 12)
    }

    /// The struct's bytes for a shader `slot`, to the vertex or fragment stage.
    func setFragment(_ pass: MTLRenderCommandEncoder, _ slot: Int) {
        floats.withUnsafeBytes { pass.setFragmentBytes($0.baseAddress!, length: $0.count, index: slot) }
    }

    func setVertex(_ pass: MTLRenderCommandEncoder, _ slot: Int) {
        floats.withUnsafeBytes { pass.setVertexBytes($0.baseAddress!, length: $0.count, index: slot) }
    }
}
