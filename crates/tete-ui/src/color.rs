//! Colours. The interface uses this one palette, taken from a moonlit lake.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Rgb(pub u8, pub u8, pub u8);

pub const BG: Rgb = Rgb::hex(0x0a151d);
pub const PANEL: Rgb = Rgb::hex(0x10212b);
pub const SELECTED: Rgb = Rgb::hex(0x193947);
pub const LINE: Rgb = Rgb::hex(0x1d3946);
pub const INK: Rgb = Rgb::hex(0xe0eae9);
pub const MUTED: Rgb = Rgb::hex(0x9bb2b8);
pub const DIM: Rgb = Rgb::hex(0x6d8a94);
pub const MOON: Rgb = Rgb::hex(0xece8d4);
pub const GLOW: Rgb = Rgb::hex(0x5b9bab);
pub const TEAL: Rgb = Rgb::hex(0x2f6172);
pub const GOOD: Rgb = Rgb::hex(0x86c79a);
pub const WARN: Rgb = Rgb::hex(0xe8b765);
pub const CRITICAL: Rgb = Rgb::hex(0xee8a76);
pub const PAPER: Rgb = Rgb::hex(0x0c1b26);

impl Rgb {
    pub const fn hex(value: u32) -> Self {
        Self((value >> 16) as u8, (value >> 8) as u8, value as u8)
    }

    /// `t` = 0 keeps `self`, 1 gives `other`.
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let blend = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Self(blend(self.0, other.0), blend(self.1, other.1), blend(self.2, other.2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_ends_at_both_colours() {
        assert_eq!(BG.mix(MOON, 0.0), BG);
        assert_eq!(BG.mix(MOON, 1.0), MOON);
        assert_eq!(Rgb(0, 0, 0).mix(Rgb(100, 200, 50), 0.5), Rgb(50, 100, 25));
        assert_eq!(BG.mix(MOON, 9.0), MOON);
    }
}
