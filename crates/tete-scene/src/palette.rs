//! Every colour of the scenery. Each layer has a family of its own so that it
//! never blends into its neighbour, and each dot takes exactly one of them.

use tete_ui::Rgb;

const fn family<const N: usize>(values: [u32; N]) -> [Rgb; N] {
    let mut colors = [Rgb(0, 0, 0); N];
    let mut i = 0;
    while i < N {
        colors[i] = Rgb::hex(values[i]);
        i += 1;
    }
    colors
}

/// Night, from the zenith down to the horizon and into the halo.
pub const SKY: [Rgb; 8] =
    family([0x0a151d, 0x0c1d2a, 0x0f2739, 0x143249, 0x1a3f5a, 0x214d6b, 0x2d6080, 0x3c7595]);

/// Far mountains: snow, lit slope, lit groove, dark slope, dark groove.
pub const FAR: [Rgb; 5] = family([0x8fa6cb, 0x5b74a4, 0x3f5688, 0x30436f, 0x263659]);

/// The ridge of the CPU: crest, lit, half lit, shaded, groove.
pub const RIDGE: [Rgb; 5] = family([0xa5ece0, 0x3f9a94, 0x2c7a78, 0x20605f, 0x184a4b]);

/// Pines from the trunk to the side that faces the moon.
pub const NEAR_PINE: [Rgb; 3] = family([0x0a1c1e, 0x14393a, 0x1f5a50]);
pub const FAR_PINE: [Rgb; 2] = family([0x123433, 0x1d4f49]);

pub const EARTH: Rgb = Rgb::hex(0x0b1f20);
pub const GRASS: Rgb = Rgb::hex(0x1b4a3e);
pub const STONE: Rgb = Rgb::hex(0x24393d);

/// Water from the surface to the bottom.
pub const SHALLOW: Rgb = Rgb::hex(0x123f63);
pub const MIDDLE: Rgb = Rgb::hex(0x0e3352);
pub const DEEP: Rgb = Rgb::hex(0x0b2842);
pub const BOTTOM: Rgb = Rgb::hex(0x071820);
pub const WATERLINE: Rgb = Rgb::hex(0x5fa3c2);
pub const RIPPLE: Rgb = Rgb::hex(0x2a6a94);
pub const TREE_REFLECTION: Rgb = Rgb::hex(0x0b2b45);

/// The moon by day, from the brightest rim to the edge of the shadow.
pub const MOON: [Rgb; 5] = family([0xfffbe8, 0xf0e8c9, 0xd9cfab, 0xbdb491, 0xa39b7d]);
/// Its night side: plain, craters, rim.
pub const NIGHT: [Rgb; 3] = family([0x15293a, 0x1d3950, 0x2f5a78]);

pub const CLOUD_TOP: Rgb = Rgb::hex(0xb4c3c6);
pub const CLOUD_BASE: Rgb = Rgb::hex(0x7d959d);

/// Lamplight: flame, glow, last trace on the water.
pub const LAMP: [Rgb; 3] = family([0xffd27a, 0xe39a45, 0x8f5a34]);

pub const STAR_WARM: Rgb = Rgb::hex(0xf3ecd0);
pub const STAR_BRIGHT: Rgb = Rgb::hex(0xb9cdd6);
pub const STAR_FAINT: Rgb = Rgb::hex(0x7c9db1);
pub const STAR_BLINK: Rgb = Rgb::hex(0x4b6c84);
pub const RAY: Rgb = Rgb::hex(0x6f8fa3);
pub const RAY_BLINK: Rgb = Rgb::hex(0x29485e);
