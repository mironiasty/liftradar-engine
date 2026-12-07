import SwiftUI

extension Color {
    /// Its red, green and blue, 0 to 1, as sRGB.
    var components: (Float, Float, Float) {
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        UIColor(self).getRed(&r, green: &g, blue: &b, alpha: &a)
        return (Float(r), Float(g), Float(b))
    }

    var simd: SIMD4<Float> {
        let (r, g, b) = components
        return SIMD4(r, g, b, 1)
    }
}
