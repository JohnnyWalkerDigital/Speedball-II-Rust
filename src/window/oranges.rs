//! Softening the game's oranges and reds before the CRT look, which
//! deepens colours a little.

/// The hues softened, in degrees: fully between the inner two, and less and
/// less out to the outer two. Yellows and purples are left alone.
const FROM: f32 = -25.0;
const FULL_FROM: f32 = 0.0;
const FULL_TO: f32 = 35.0;
const TO: f32 = 55.0;

/// `pixel` (`0xAARRGGBB`) with its colour reduced by `amount` (0 to 1) if it
/// is red or orange. It stays as bright.
pub fn soften(pixel: u32, amount: f32) -> u32 {
    let [b, g, r, a] = pixel.to_le_bytes();
    let (red, green, blue) = (f32::from(r), f32::from(g), f32::from(b));
    // Every hue softened has more red than anything else.
    let spread = red - green.min(blue);
    if r < g || r < b || spread == 0.0 {
        return pixel;
    }
    let hue = (green - blue) / spread * 60.0;
    let weight = ((hue - FROM) / (FULL_FROM - FROM))
        .min((TO - hue) / (TO - FULL_TO))
        .clamp(0.0, 1.0);
    let grey = 0.299 * red + 0.587 * green + 0.114 * blue;
    let soft = |channel: f32| (channel + (grey - channel) * amount * weight).round() as u8;
    u32::from_le_bytes([soft(blue), soft(green), soft(red), a])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reds_and_oranges_soften() {
        for other in [
            0x6688AA, 0x22AA44, 0xEEEE22, 0x8844CC, 0x888888, 0x000000, 0xFFFFFF,
        ] {
            assert_eq!(soften(other, 0.5), other, "{other:06X}");
        }
        assert_eq!(soften(0xEE8822, 0.0), 0xEE8822);
        // Orange: halfway to its grey.
        assert_eq!(soften(0xFFEE8822, 0.5), 0xFFC4915E);
        assert_ne!(soften(0xEE4422, 0.5), 0xEE4422);
    }
}
