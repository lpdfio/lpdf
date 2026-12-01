//! Sines and cosines worked out with arithmetic alone, so that every build of the engine writes the same numbers.

/// The sine and the cosine of `angle` radians, worked out with arithmetic alone: the angle's quarter turns, and a
/// series for the rest, which is at most an eighth of a turn from zero. The `sin` and `cos` of a platform's libm round
/// their last digit differently from one build to the next, and the WASI build's moved a coordinate of a donut's PDF by
/// 0.001 from the native one's, so the same document gave a different file. Addition, multiplication and division are
/// the same everywhere, so the arcs, a layer's rotation and a gradient's angle are too.
pub(crate) fn sin_cos(angle: f32) -> (f64, f64) {
    use std::f64::consts::FRAC_PI_2;
    let angle = f64::from(angle);
    let quarters = (angle / FRAC_PI_2 + 0.5).floor();
    let rest = angle - quarters * FRAC_PI_2;
    let square = rest * rest;
    let sin = rest * (1.0 - square / 6.0 * (1.0 - square / 20.0 * (1.0 - square / 42.0 * (1.0 - square / 72.0
        * (1.0 - square / 110.0 * (1.0 - square / 156.0))))));
    let cos = 1.0 - square / 2.0 * (1.0 - square / 12.0 * (1.0 - square / 30.0 * (1.0 - square / 56.0
        * (1.0 - square / 90.0 * (1.0 - square / 132.0 * (1.0 - square / 182.0))))));
    // The sine and the cosine of the quarter turns, which are 0, 1 or -1.
    match (quarters as i64).rem_euclid(4) {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    }
}

#[cfg(test)]
mod tests {
    use super::sin_cos;

    #[test]
    fn the_sine_and_the_cosine_agree_with_the_library_to_a_millionth() {
        for step in 0..=720 {
            let angle = step as f32 * std::f32::consts::TAU / 720.0;
            let (sin, cos) = sin_cos(angle);
            assert!((sin - f64::from(angle).sin()).abs() < 1e-6, "sin {angle}");
            assert!((cos - f64::from(angle).cos()).abs() < 1e-6, "cos {angle}");
        }
        let (sin, cos) = sin_cos(std::f32::consts::FRAC_PI_2);
        assert!((sin - 1.0).abs() < 1e-6 && cos.abs() < 1e-6, "a quarter turn");
    }
}
