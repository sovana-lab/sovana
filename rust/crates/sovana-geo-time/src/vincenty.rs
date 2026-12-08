//! WGS-84 Vincenty inverse geodesic azimuth & distance with antipodal spherical fallback.

use crate::ephemeris::{BRANCHES_VI, DEG2RAD, RAD2DEG, floor_mod, js_round};
use crate::types::MigrationAzimuthResult;

const WGS84_A: f64 = 6_378_137.0;
const WGS84_F: f64 = 1.0 / 298.257_223_563;
const WGS84_B: f64 = WGS84_A * (1.0 - WGS84_F);

/// Compute WGS-84 geodesic distance (meters) and forward azimuth palace sector between two points.
pub fn compute_migration_azimuth(
    origin_lat_deg: f64,
    origin_lon_deg: f64,
    dest_lat_deg: f64,
    dest_lon_deg: f64,
) -> MigrationAzimuthResult {
    let phi1 = origin_lat_deg * DEG2RAD;
    let phi2 = dest_lat_deg * DEG2RAD;
    let l = (dest_lon_deg - origin_lon_deg) * DEG2RAD;

    if (phi1 - phi2).abs() < 1e-12 && l.abs() < 1e-12 {
        return MigrationAzimuthResult {
            distance_meters: 0,
            forward_azimuth_milli_deg: 0,
            forward_azimuth_deg: 0.0,
            palace_branch: 0,
            palace_branch_vi: BRANCHES_VI[0].to_string(),
            is_significant_migration: false,
            is_sector_boundary_ambiguous: false,
            min_sector_boundary_milli_deg: 15_000,
        };
    }

    let u1 = ((1.0 - WGS84_F) * phi1.tan()).atan();
    let u2 = ((1.0 - WGS84_F) * phi2.tan()).atan();
    let sin_u1 = u1.sin();
    let cos_u1 = u1.cos();
    let sin_u2 = u2.sin();
    let cos_u2 = u2.cos();

    let mut lambda = l;
    let mut sin_sigma = 0.0;
    let mut cos_sigma = 0.0;
    let mut sigma = 0.0;
    let mut cos2_alpha = 0.0;
    let mut cos2_sigma_m = 0.0;
    let mut converged = false;

    for _ in 0..200 {
        let sin_lambda = lambda.sin();
        let cos_lambda = lambda.cos();
        sin_sigma = ((cos_u2 * sin_lambda).powi(2)
            + (cos_u1 * sin_u2 - sin_u1 * cos_u2 * cos_lambda).powi(2))
        .sqrt();
        if sin_sigma == 0.0 {
            converged = true;
            break;
        }
        cos_sigma = sin_u1 * sin_u2 + cos_u1 * cos_u2 * cos_lambda;
        sigma = sin_sigma.atan2(cos_sigma);
        let sin_alpha = (cos_u1 * cos_u2 * sin_lambda) / sin_sigma;
        cos2_alpha = 1.0 - sin_alpha.powi(2);
        cos2_sigma_m = if cos2_alpha != 0.0 {
            cos_sigma - (2.0 * sin_u1 * sin_u2) / cos2_alpha
        } else {
            0.0
        };
        let c = (WGS84_F / 16.0) * cos2_alpha * (4.0 + WGS84_F * (4.0 - 3.0 * cos2_alpha));
        let lambda_prev = lambda;
        lambda = l
            + (1.0 - c)
                * WGS84_F
                * sin_alpha
                * (sigma
                    + c * sin_sigma
                        * (cos2_sigma_m
                            + c * cos_sigma * (-1.0 + 2.0 * cos2_sigma_m.powi(2))));
        if (lambda - lambda_prev).abs() < 1e-12 {
            converged = true;
            break;
        }
    }

    let (distance_meters, alpha1_deg) = if converged && sin_sigma > 0.0 {
        let u_sq = (cos2_alpha * (WGS84_A.powi(2) - WGS84_B.powi(2))) / WGS84_B.powi(2);
        let a = 1.0 + (u_sq / 16384.0) * (4096.0 + u_sq * (-768.0 + u_sq * (320.0 - 175.0 * u_sq)));
        let b = (u_sq / 1024.0) * (256.0 + u_sq * (-128.0 + u_sq * (74.0 - 47.0 * u_sq)));
        let delta_sigma = b
            * sin_sigma
            * (cos2_sigma_m
                + (b / 4.0)
                    * (cos_sigma * (-1.0 + 2.0 * cos2_sigma_m.powi(2))
                        - (b / 6.0)
                            * cos2_sigma_m
                            * (-3.0 + 4.0 * sin_sigma.powi(2))
                            * (-3.0 + 4.0 * cos2_sigma_m.powi(2))));
        let s = WGS84_B * a * (sigma - delta_sigma);
        let alpha1 = (cos_u2 * lambda.sin())
            .atan2(cos_u1 * sin_u2 - sin_u1 * cos_u2 * lambda.cos());
        (js_round(s), alpha1 * RAD2DEG)
    } else {
        let d_sigma = (phi1.sin() * phi2.sin() + phi1.cos() * phi2.cos() * l.cos())
            .clamp(-1.0, 1.0)
            .acos();
        let y = l.sin() * phi2.cos();
        let x = phi1.cos() * phi2.sin() - phi1.sin() * phi2.cos() * l.cos();
        (js_round(6_371_008.8 * d_sigma), y.atan2(x) * RAD2DEG)
    };

    let forward_azimuth_milli_deg = floor_mod(js_round(alpha1_deg * 1000.0), 360_000);
    let shifted = (forward_azimuth_milli_deg + 15_000) % 360_000;
    let palace_branch = (shifted / 30_000) as usize;
    let rem = shifted % 30_000;
    let min_sector_boundary_milli_deg = rem.min(30_000 - rem);

    MigrationAzimuthResult {
        distance_meters,
        forward_azimuth_milli_deg,
        forward_azimuth_deg: (forward_azimuth_milli_deg as f64) / 1000.0,
        palace_branch,
        palace_branch_vi: BRANCHES_VI[palace_branch].to_string(),
        is_significant_migration: distance_meters >= 30_000,
        is_sector_boundary_ambiguous: min_sector_boundary_milli_deg <= 2_000,
        min_sector_boundary_milli_deg,
    }
}
