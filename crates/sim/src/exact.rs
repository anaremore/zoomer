//! Mathematics that comes out the same on every computer, to the last bit.
//!
//! The standard library hands sines, tangents and the like to the operating system,
//! and those differ in the last bits between Windows, macOS and Linux. A tiny
//! difference grows until a round goes another way, so a recorded round would not play
//! back elsewhere. The rules therefore only use what is in here, next to `+ - * /`,
//! square roots and rounding, which are exact by definition. A test looks for slips.
//!
//! These come from the `libm` crate, which is plain Rust. Its only parts that depend on
//! the processor are square roots, rounding and fused multiplication. Square roots are
//! exact either way, and the functions used here never fuse. The version is pinned, as
//! another one may round differently: that would be a change of the rules.
//!
//! `max` and `min` may give either zero when asked to choose between 0 and -0, and
//! processors do differ there. That is harmless as long as nothing looks at the sign of
//! a zero, so everything in here that depends on a sign treats both alike.

use std::cmp::Ordering;

pub trait Exact: Sized {
    fn sine(self) -> Self;
    fn cosine(self) -> Self;
    fn sine_cosine(self) -> (Self, Self);
    fn tangent(self) -> Self;
    fn arcsine(self) -> Self;
    fn arctangent(self) -> Self;
    /// The angle of the point `(x, self)`, like `atan2`.
    fn angle_over(self, x: Self) -> Self;
    fn exponential(self) -> Self;
    fn cube_root(self) -> Self;
    fn squared(self) -> Self;
    fn cubed(self) -> Self;
    /// The long side of a right triangle, like `hypot`.
    fn long_side(self, other: Self) -> Self;
    /// What is left after taking away `size` as often as it fits: from 0 up to `size`.
    fn wrapped(self, size: Self) -> Self;
    /// 1 or -1. Zero counts as positive, whatever its sign.
    fn sign(self) -> Self;
    /// The same size with the sign of `other`, where zero is positive.
    fn signed_like(self, other: Self) -> Self;
    /// For sorting. Both zeros are equal.
    fn order(&self, other: &Self) -> Ordering;
}

impl Exact for f32 {
    #[inline]
    fn sine(self) -> f32 {
        libm::sinf(self)
    }

    #[inline]
    fn cosine(self) -> f32 {
        libm::cosf(self)
    }

    #[inline]
    fn sine_cosine(self) -> (f32, f32) {
        libm::sincosf(self)
    }

    #[inline]
    fn tangent(self) -> f32 {
        libm::tanf(self)
    }

    #[inline]
    fn arcsine(self) -> f32 {
        libm::asinf(self)
    }

    #[inline]
    fn arctangent(self) -> f32 {
        libm::atanf(self)
    }

    #[inline]
    fn angle_over(self, x: f32) -> f32 {
        // Adding zero turns -0 into 0.
        libm::atan2f(self + 0.0, x + 0.0)
    }

    #[inline]
    fn exponential(self) -> f32 {
        libm::expf(self)
    }

    #[inline]
    fn cube_root(self) -> f32 {
        libm::cbrtf(self)
    }

    #[inline]
    fn squared(self) -> f32 {
        self * self
    }

    #[inline]
    fn cubed(self) -> f32 {
        self * self * self
    }

    #[inline]
    fn long_side(self, other: f32) -> f32 {
        // With room to spare, so that it neither overflows nor vanishes.
        let (a, b) = (f64::from(self), f64::from(other));
        (a * a + b * b).sqrt() as f32
    }

    #[inline]
    fn wrapped(self, size: f32) -> f32 {
        // Nearly always it already fits.
        let rest = if self.abs() < size { self } else { libm::fmodf(self, size) };
        if rest < 0.0 { rest + size } else { rest }
    }

    #[inline]
    fn sign(self) -> f32 {
        if self < 0.0 { -1.0 } else { 1.0 }
    }

    #[inline]
    fn signed_like(self, other: f32) -> f32 {
        if other < 0.0 { -self.abs() } else { self.abs() }
    }

    #[inline]
    fn order(&self, other: &f32) -> Ordering {
        (self + 0.0).total_cmp(&(other + 0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything that may differ between systems, or depends on the sign of a zero.
    const FORBIDDEN: [&str; 38] = [
        "sin", "cos", "tan", "sin_cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "asinh",
        "acosh", "atanh", "exp", "exp2", "exp_m1", "ln", "ln_1p", "log", "log2", "log10", "powf", "powi", "hypot",
        "cbrt", "gamma", "ln_gamma", "erf", "erfc", "mul_add", "signum", "copysign", "total_cmp", "rem_euclid",
        "div_euclid", "is_sign_negative", "is_sign_positive",
    ];
    /// Whole numbers, and a sign that was put there on purpose.
    const FINE: [&str; 3] = [" as i64", "self.gear.signum()", "if speed.is_sign_negative()"];

    /// The names of forbidden functions that a line of code calls or hands on.
    fn slips(line: &str) -> Vec<&'static str> {
        let code = line.split("//").next().unwrap_or_default();
        if FINE.iter().any(|f| code.contains(f)) {
            return Vec::new();
        }
        let is_name = |c: char| c.is_alphanumeric() || c == '_';
        FORBIDDEN
            .into_iter()
            .filter(|name| {
                code.match_indices(name).any(|(at, _)| {
                    let before = &code[..at];
                    let after = code[at + name.len()..].chars().next();
                    (before.ends_with('.') || before.ends_with("f32::") || before.ends_with("f64::"))
                        && !after.is_some_and(is_name)
                })
            })
            .collect()
    }

    /// If this fails, use the functions above instead. See the top of this file.
    #[test]
    fn the_rules_only_use_exact_functions() {
        fn look(folder: &std::path::Path, found: &mut Vec<String>, files: &mut usize) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    look(&path, found, files);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("exact.rs") {
                    *files += 1;
                    let text = std::fs::read_to_string(&path).unwrap();
                    // Tests come last in every file, and may use anything.
                    let rules = text.split("#[cfg(test)]\nmod tests").next().unwrap();
                    for (i, line) in rules.lines().enumerate() {
                        for name in slips(line) {
                            let file = path.file_name().unwrap().to_string_lossy();
                            found.push(format!("{file}:{}: {name}", i + 1));
                        }
                    }
                }
            }
        }
        let (mut found, mut files) = (Vec::new(), 0);
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found, &mut files);
        assert!(files > 8, "looked at {files} files");
        assert!(found.is_empty(), "these differ between systems, see exact.rs:\n{}", found.join("\n"));
    }

    #[test]
    fn slips_are_noticed() {
        for bad in ["x.sin()", "f32::hypot(a, b)", ".map(f32::cos)", "a.mul_add(b, c)", "(x).powf(1.5) // fine"] {
            assert_eq!(slips(bad).len(), 1, "{bad}");
        }
        for good in ["x.sine()", "sin * cos", "// x.sin()", "a.sin_x()", "w.expect(\"\")", "(a as i64).rem_euclid(b as i64)"] {
            assert!(slips(good).is_empty(), "{good}");
        }
    }

    /// Close to what the system says, so the game feels the same.
    #[test]
    fn as_good_as_the_standard_library() {
        let near = |a: f32, b: f32, x: f32| {
            assert!((a - b).abs() <= 2.5e-7 * b.abs().max(1e-3), "{a} {b} at {x}");
        };
        for i in -40_000..40_000 {
            let x = i as f32 * 0.000_37;
            near(x.sine(), (x as f64).sin() as f32, x);
            near(x.cosine(), (x as f64).cos() as f32, x);
            assert_eq!(x.sine_cosine(), (x.sine(), x.cosine()));
            near(x.arctangent(), (x as f64).atan() as f32, x);
            near(x.exponential(), (x as f64).exp() as f32, x);
            near(x.cube_root(), (x as f64).cbrt() as f32, x);
            near((x / 15.0).arcsine(), ((x / 15.0) as f64).asin() as f32, x);
            near((x / 12.0).tangent(), ((x / 12.0) as f64).tan() as f32, x);
            near(x.angle_over(1.7 - x), (x as f64).atan2((1.7 - x) as f64) as f32, x);
            assert_eq!(x.wrapped(6.0), x.rem_euclid(6.0), "{x}");
        }
        assert_eq!(3.0_f32.long_side(-4.0), 5.0);
        assert_eq!((2.0_f32.squared(), (-2.0_f32).cubed()), (4.0, -8.0));
    }

    #[test]
    fn both_zeros_are_alike() {
        for zero in [0.0_f32, -0.0] {
            assert_eq!((zero.sign(), 2.0_f32.signed_like(zero)), (1.0, 2.0));
            assert_eq!(zero.angle_over(-1.0), std::f32::consts::PI);
            assert_eq!(1.0_f32.angle_over(zero), std::f32::consts::FRAC_PI_2);
            assert_eq!(zero.order(&-zero), Ordering::Equal);
        }
    }
}
