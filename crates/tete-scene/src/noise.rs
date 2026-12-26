//! Irregularity that is the same every time.

/// A value from 0 to 1. `kind` keeps different uses apart.
pub fn noise(i: i32, kind: i32) -> f64 {
    let v = (f64::from(i + 1) * 12.9898 + f64::from(kind) * 78.233).sin() * 43_758.545_3;
    v - v.floor()
}

/// A whole number from 0 up to, but not including, `below`.
pub fn pick(i: i32, kind: i32, below: i32) -> i32 {
    (noise(i, kind) * f64::from(below)).floor() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_in_range_and_repeats() {
        for i in -50..2000 {
            assert!((0.0..1.0).contains(&noise(i, 7)));
            assert!((0..5).contains(&pick(i, 3, 5)));
            assert_eq!(noise(i, 7), noise(i, 7));
        }
    }
}
