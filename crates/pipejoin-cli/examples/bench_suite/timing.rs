//! Paired-bootstrap statistics for benchmark timing samples.

use crate::common;
use crate::constants::{BOOTSTRAP_RESAMPLES, BOOTSTRAP_SEED, CI_HIGH_PERMILLE, CI_LOW_PERMILLE};

const SPLITMIX_GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
const SPLITMIX_MIX_A: u64 = 0xBF58_476D_1CE4_E5B9;
const SPLITMIX_MIX_B: u64 = 0x94D0_49BB_1331_11EB;
const PERMILLE: usize = 1000;

fn splitmix_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(SPLITMIX_GAMMA);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(SPLITMIX_MIX_A);
    value = (value ^ (value >> 27)).wrapping_mul(SPLITMIX_MIX_B);
    value ^ (value >> 31)
}

fn percentile_index(length: usize, permille: usize) -> usize {
    if length <= 1 {
        return 0;
    }
    let numerator = (length - 1)
        .saturating_mul(permille)
        .saturating_add(PERMILLE / 2);
    (numerator / PERMILLE).min(length - 1)
}

/// Percentile bootstrap 95% confidence interval for the median of paired
/// samples. Deterministic for a fixed input order.
pub(crate) fn bootstrap_median_ci(values: &[f64]) -> Option<(f64, f64)> {
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let count = u32::try_from(values.len()).ok()?;
    let divisor = u64::from(count);
    let mut state = BOOTSTRAP_SEED;
    let mut medians = Vec::with_capacity(BOOTSTRAP_RESAMPLES);
    let mut resample = Vec::with_capacity(values.len());
    for _ in 0..BOOTSTRAP_RESAMPLES {
        resample.clear();
        for _ in 0..values.len() {
            let index = usize::try_from(splitmix_next(&mut state) % divisor).unwrap_or(0);
            resample.push(values.get(index).copied().unwrap_or(0.0));
        }
        medians.push(common::median(&resample));
    }
    medians.sort_by(f64::total_cmp);
    let low = *medians.get(percentile_index(medians.len(), CI_LOW_PERMILLE))?;
    let high = *medians.get(percentile_index(medians.len(), CI_HIGH_PERMILLE))?;
    Some((low.min(high), low.max(high)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bootstrap_is_deterministic_and_ordered() {
        let values = [2.0, 2.1, 1.9, 2.0, 2.2, 1.95, 2.05];
        let first = bootstrap_median_ci(&values);
        let second = bootstrap_median_ci(&values);
        assert_eq!(first, second);
        let Some((low, high)) = first else {
            panic!("expected a CI");
        };
        assert!(low <= 2.0 && 2.0 <= high, "CI {low}..{high}");
        assert!(low <= high);
    }

    #[test]
    fn bootstrap_handles_single_empty_and_non_finite_values() {
        assert_eq!(bootstrap_median_ci(&[3.5]), Some((3.5, 3.5)));
        assert_eq!(bootstrap_median_ci(&[]), None);
        assert_eq!(bootstrap_median_ci(&[1.0, f64::NAN]), None);
        assert_eq!(bootstrap_median_ci(&[f64::INFINITY]), None);
    }

    #[test]
    fn percentile_index_clamps_edges() {
        assert_eq!(percentile_index(1, 25), 0);
        assert_eq!(percentile_index(4000, 25), 100);
        assert_eq!(percentile_index(4000, 975), 3899);
    }
}
