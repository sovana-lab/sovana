//! Official IAU 2000B 77-term nutation series (McCarthy & Luzum 2003 / USNO Circular 179 Table 5.3a)
//! and IAU 2006 Fukushima-Williams (P03) frame-bias + precession matrix.

use crate::time::{DAYS_PER_CENTURY, JD_J2000};
use core::f64::consts::PI;

const ARCSEC2RAD: f64 = PI / (180.0 * 3600.0);
const TENTH_USEC_2_RAD: f64 = ARCSEC2RAD / 1.0e7;
const ASEC360: f64 = 1_296_000.0;

#[derive(Clone, Copy)]
struct Iau2000bTerm {
    m: i8,
    mp: i8,
    f: i8,
    d: i8,
    om: i8,
    s_0: i32,
    s_t: i32,
    s_c: i32,
    c_0: i32,
    c_t: i32,
    c_s: i32,
}

#[allow(clippy::too_many_arguments)]
const fn term(
    m: i8,
    mp: i8,
    f: i8,
    d: i8,
    om: i8,
    s_0: i32,
    s_t: i32,
    s_c: i32,
    c_0: i32,
    c_t: i32,
    c_s: i32,
) -> Iau2000bTerm {
    Iau2000bTerm {
        m,
        mp,
        f,
        d,
        om,
        s_0,
        s_t,
        s_c,
        c_0,
        c_t,
        c_s,
    }
}

/// Official USNO Circular 179 Table 5.3a 77-term luni-solar series (tenths of microarcseconds).
static IAU_2000B_TERMS: [Iau2000bTerm; 77] = [
    term(0, 0, 0, 0, 1, -172_064_161, -174_666, 33_386, 92_052_331, 9_086, 15_377),
    term(0, 0, 2, -2, 2, -13_170_906, -1_675, -13_696, 5_730_336, -3_015, -4_587),
    term(0, 0, 2, 0, 2, -2_276_413, -234, 2_796, 978_459, -485, 1_374),
    term(0, 0, 0, 0, 2, 2_074_554, 207, -698, -897_492, 470, -291),
    term(0, 1, 0, 0, 0, 1_475_877, -3_633, 11_817, 73_871, -184, -1_924),
    term(0, 1, 2, -2, 2, -516_821, 1_226, -524, 224_386, -677, -174),
    term(1, 0, 0, 0, 0, 711_159, 73, -872, -6_750, 0, 358),
    term(0, 0, 2, 0, 1, -387_298, -367, 380, 200_728, 18, 318),
    term(1, 0, 2, 0, 2, -301_461, -36, 816, 129_025, -63, 367),
    term(0, -1, 2, -2, 2, 215_829, -494, 111, -95_929, 299, 132),
    term(0, 0, 2, -2, 1, 128_227, 137, 181, -68_982, -9, 39),
    term(-1, 0, 2, 0, 2, 123_457, 11, 19, -53_311, 32, -4),
    term(-1, 0, 0, 2, 0, 156_994, 10, -168, -1_235, 0, 82),
    term(1, 0, 0, 0, 1, 63_110, 63, 27, -33_228, 0, -9),
    term(-1, 0, 0, 0, 1, -57_976, -63, -189, 31_429, 0, -75),
    term(-1, 0, 2, 2, 2, -59_641, -11, 149, 25_543, -11, 66),
    term(1, 0, 2, 0, 1, -51_613, -42, 129, 26_366, 0, 78),
    term(-2, 0, 2, 0, 1, 45_893, 50, 31, -24_236, -10, 20),
    term(0, 0, 0, 2, 0, 63_384, 11, -150, -1_220, 0, 29),
    term(0, 0, 2, 2, 2, -38_571, -1, 158, 16_452, -11, 68),
    term(0, -2, 2, -2, 2, 32_481, 0, 0, -13_870, 0, 0),
    term(-2, 0, 0, 2, 0, -47_722, 0, -18, 477, 0, -25),
    term(2, 0, 2, 0, 2, -31_046, -1, 131, 13_238, -11, 59),
    term(1, 0, 2, -2, 2, 28_593, 0, -1, -12_338, 10, -3),
    term(-1, 0, 2, 0, 1, 20_441, 21, 10, -10_758, 0, -3),
    term(2, 0, 0, 0, 0, 29_243, 0, -74, -609, 0, 13),
    term(0, 0, 2, 0, 0, 25_887, 0, -66, -550, 0, 11),
    term(0, 1, 0, 0, 1, -14_053, -25, 79, 8_551, -2, -45),
    term(-1, 0, 0, 2, 1, 15_164, 10, 11, -8_001, 0, -1),
    term(0, 2, 2, -2, 2, -15_794, 72, -16, 6_850, -42, -5),
    term(0, 0, -2, 2, 0, 21_783, 0, 13, -167, 0, 13),
    term(1, 0, 0, -2, 1, -12_873, -10, -37, 6_953, 0, -14),
    term(0, -1, 0, 0, 1, -12_654, 11, 63, 6_415, 0, 26),
    term(-1, 0, 2, 2, 1, -10_204, 0, 25, 5_222, 0, 15),
    term(0, 2, 0, 0, 0, 16_707, -85, -10, 168, -1, 10),
    term(1, 0, 2, 2, 2, -7_691, 0, 44, 3_268, 0, 19),
    term(-2, 0, 2, 0, 0, -11_024, 0, -14, 104, 0, 2),
    term(0, 1, 2, 0, 2, 7_566, -21, -11, -3_250, 0, -5),
    term(0, 0, 2, 2, 1, -6_637, -11, 25, 3_353, 0, 14),
    term(0, -1, 2, 0, 2, -7_141, 21, 8, 3_070, 0, 4),
    term(0, 0, 0, 2, 1, -6_302, -11, 2, 3_272, 0, 4),
    term(1, 0, 2, -2, 1, 5_800, 10, 2, -3_045, 0, -1),
    term(2, 0, 2, -2, 2, 6_443, 0, -7, -2_768, 0, -4),
    term(-2, 0, 0, 2, 1, -5_774, -11, -15, 3_041, 0, -5),
    term(2, 0, 2, 0, 1, -5_350, 0, 21, 2_695, 0, 12),
    term(0, -1, 2, -2, 1, -4_752, -11, -3, 2_719, 0, -3),
    term(0, 0, 0, -2, 1, -4_940, -11, -21, 2_720, 0, -9),
    term(-1, -1, 0, 2, 0, 7_350, 0, -8, -51, 0, 4),
    term(2, 0, 0, -2, 1, 4_065, 0, 6, -2_206, 0, 1),
    term(1, 0, 0, 2, 0, 6_579, 0, -24, -199, 0, 2),
    term(0, 1, 2, -2, 1, 3_579, 0, 5, -1_900, 0, 1),
    term(1, -1, 0, 0, 0, 4_725, 0, -6, -41, 0, 3),
    term(-2, 0, 2, 0, 2, -3_075, 0, -2, 1_313, 0, -1),
    term(3, 0, 2, 0, 2, -2_904, 0, 15, 1_233, 0, 7),
    term(0, -1, 0, 2, 0, 4_348, 0, -10, -81, 0, 2),
    term(1, -1, 2, 0, 2, -2_878, 0, 8, 1_232, 0, 4),
    term(0, 0, 0, 1, 0, -4_230, 0, 5, -20, 0, -2),
    term(-1, -1, 2, 2, 2, -2_819, 0, 7, 1_207, 0, 3),
    term(-1, 0, 2, 0, 0, -4_056, 0, 5, 40, 0, -2),
    term(0, -1, 2, 2, 2, -2_647, 0, 11, 1_129, 0, 5),
    term(-2, 0, 0, 0, 1, -2_294, 0, -10, 1_266, 0, -4),
    term(1, 1, 2, 0, 2, 2_481, 0, -7, -1_062, 0, -3),
    term(2, 0, 0, 0, 1, 2_179, 0, -2, -1_129, 0, -2),
    term(-1, 1, 0, 1, 0, 3_276, 0, 1, -9, 0, 0),
    term(1, 1, 0, 0, 0, -3_389, 0, 5, 35, 0, -2),
    term(1, 0, 2, 0, 0, 3_339, 0, -13, -107, 0, 1),
    term(-1, 0, 2, -2, 1, -1_987, 0, -6, 1_073, 0, -2),
    term(1, 0, 0, 0, 2, -1_981, 0, 0, 854, 0, 0),
    term(-1, 0, 0, 1, 0, 4_026, 0, -353, -553, 0, -139),
    term(0, 0, 2, 1, 2, 1_660, 0, -5, -710, 0, -2),
    term(-1, 0, 2, 4, 2, -1_521, 0, 9, 647, 0, 4),
    term(-1, 1, 0, 1, 1, 1_314, 0, 0, -700, 0, 0),
    term(0, -2, 2, -2, 1, -1_283, 0, 0, 672, 0, 0),
    term(1, 0, 2, 2, 1, -1_331, 0, 8, 663, 0, 4),
    term(-2, 0, 2, 2, 2, 1_383, 0, -2, -594, 0, -2),
    term(-1, 0, 0, 0, 2, 1_405, 0, 4, -610, 0, 2),
    term(1, 1, 2, -2, 2, 1_290, 0, 0, -556, 0, 0),
];

/// Compute IAU 2000B Earth nutation `(delta_psi_rad, delta_epsilon_rad)`.
pub fn iau2000b_nutation(jd_tt: f64) -> (f64, f64) {
    let t = (jd_tt - JD_J2000) / DAYS_PER_CENTURY;

    // Linear Delaunay arguments per IAU 2000B specification (Simon et al. 1994 linear terms)
    let fa_l = ((485_868.249_036 + 1_717_915_923.217_8 * t) % ASEC360) * ARCSEC2RAD;
    let fa_lp = ((1_287_104.793_05 + 129_596_581.048_1 * t) % ASEC360) * ARCSEC2RAD;
    let fa_f = ((335_779.526_232 + 1_739_527_262.847_8 * t) % ASEC360) * ARCSEC2RAD;
    let fa_d = ((1_072_260.703_69 + 1_602_961_601.209_0 * t) % ASEC360) * ARCSEC2RAD;
    let fa_om = ((450_160.398_036 - 6_962_890.543_1 * t) % ASEC360) * ARCSEC2RAD;

    // IAU 2000B planetary offset (-0.000135", +0.000388") in tenths of a microarcsecond
    let mut dpsi_01uas = -1_350.0_f64;
    let mut deps_01uas = 3_880.0_f64;

    for row in &IAU_2000B_TERMS {
        let arg = f64::from(row.m) * fa_l
            + f64::from(row.mp) * fa_lp
            + f64::from(row.f) * fa_f
            + f64::from(row.d) * fa_d
            + f64::from(row.om) * fa_om;
        let (sarg, carg) = arg.sin_cos();
        dpsi_01uas += (f64::from(row.s_0) + f64::from(row.s_t) * t) * sarg
            + f64::from(row.s_c) * carg;
        deps_01uas += (f64::from(row.c_0) + f64::from(row.c_t) * t) * carg
            + f64::from(row.c_s) * sarg;
    }

    (dpsi_01uas * TENTH_USEC_2_RAD, deps_01uas * TENTH_USEC_2_RAD)
}

/// Active right-handed passive coordinate rotation about X by `angle_rad`.
#[inline]
pub fn rot_x(a: f64) -> [[f64; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]
}

/// Active right-handed passive coordinate rotation about Z by `angle_rad`.
#[inline]
pub fn rot_z(a: f64) -> [[f64; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// Multiply two 3x3 row-major matrices `a * b`.
#[inline]
pub fn mat_mul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0_f64; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

/// Multiply a 3x3 row-major matrix by a column 3-vector.
#[inline]
pub fn mat_vec(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// IAU 2006 Fukushima-Williams (Capitaine et al. 2003 / USNO Circ. 179) frame-bias + precession
/// matrix `P * B` (ICRF -> Mean Equator/Equinox of Date) and mean obliquity `epsa` in radians.
pub fn p03_bias_precession_matrix(t_centuries: f64) -> ([[f64; 3]; 3], f64) {
    let t = t_centuries;
    let gamb = (-0.052_928
        + 10.556_378 * t
        + 0.493_204_4 * t.powi(2)
        - 0.000_312_38 * t.powi(3)
        - 0.000_002_788 * t.powi(4)
        + 0.000_000_026_0 * t.powi(5))
        * ARCSEC2RAD;
    let phib = (84_381.412_819
        - 46.811_016 * t
        + 0.051_126_8 * t.powi(2)
        + 0.000_532_89 * t.powi(3)
        - 0.000_000_440 * t.powi(4)
        - 0.000_000_017_6 * t.powi(5))
        * ARCSEC2RAD;
    let psib = (-0.041_775
        + 5_038.481_484 * t
        + 1.558_417_5 * t.powi(2)
        - 0.000_185_22 * t.powi(3)
        - 0.000_026_452 * t.powi(4)
        - 0.000_000_014_8 * t.powi(5))
        * ARCSEC2RAD;
    let epsa = (84_381.406
        - 46.836_769 * t
        - 0.000_183_1 * t.powi(2)
        + 0.002_003_40 * t.powi(3)
        - 0.000_000_576 * t.powi(4)
        - 0.000_000_043_4 * t.powi(5))
        * ARCSEC2RAD;

    let m = mat_mul(
        &rot_x(-epsa),
        &mat_mul(&rot_z(-psib), &mat_mul(&rot_x(phib), &rot_z(gamb))),
    );
    (m, epsa)
}

/// Classical nutation matrix `N = Rx(-eps_true) * Rz(-dpsi) * Rx(eps_mean)`.
#[inline]
pub fn nutation_matrix(eps_mean_rad: f64, eps_true_rad: f64, dpsi_rad: f64) -> [[f64; 3]; 3] {
    mat_mul(&rot_x(-eps_true_rad), &mat_mul(&rot_z(-dpsi_rad), &rot_x(eps_mean_rad)))
}

/// Complete ICRF -> True Equator and Equinox of Date (TOD) rotation and orientation angles at `jd_tt`.
///
/// Returns `(npb_matrix, pb_matrix, dpsi_rad, deps_rad, eps_mean_rad, eps_true_rad)`.
pub struct FrameRotation {
    pub npb: [[f64; 3]; 3],
    pub pb: [[f64; 3]; 3],
    pub dpsi_rad: f64,
    pub deps_rad: f64,
    pub eps_mean_rad: f64,
    pub eps_true_rad: f64,
}

pub fn frame_rotation_at(jd_tt: f64) -> FrameRotation {
    let t = (jd_tt - JD_J2000) / DAYS_PER_CENTURY;
    let (pb, eps_mean_rad) = p03_bias_precession_matrix(t);
    let (dpsi_rad, deps_rad) = iau2000b_nutation(jd_tt);
    let eps_true_rad = eps_mean_rad + deps_rad;
    let n = nutation_matrix(eps_mean_rad, eps_true_rad, dpsi_rad);
    let npb = mat_mul(&n, &pb);
    FrameRotation {
        npb,
        pb,
        dpsi_rad,
        deps_rad,
        eps_mean_rad,
        eps_true_rad,
    }
}
