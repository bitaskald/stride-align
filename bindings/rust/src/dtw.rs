use crate::error::Result;
use crate::ffi;

#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum DtwDistance {
    L1 = 0,
    #[default]
    L2Squared = 1,
}

/// Dynamic-time-warping options. `None` fields disable the corresponding bound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DtwOptions {
    /// `None` is unrestricted; values in `(0, 1)` are fractions, and integer
    /// values are absolute Sakoe-Chiba radii.
    pub window: Option<f64>,
    pub distance: DtwDistance,
    pub score_cutoff: Option<f64>,
}

impl Default for DtwOptions {
    fn default() -> Self {
        Self {
            window: None,
            distance: DtwDistance::L2Squared,
            score_cutoff: None,
        }
    }
}

impl DtwOptions {
    fn native(self) -> (f64, i32, f64) {
        (
            self.window.unwrap_or(-1.0),
            self.distance as i32,
            self.score_cutoff.unwrap_or(-1.0),
        )
    }
}

pub fn dtw(query: &[f64], target: &[f64], options: Option<&DtwOptions>) -> Result<f64> {
    let (window, distance, cutoff) = options.copied().unwrap_or_default().native();
    ffi::dtw(query, target, window, distance, cutoff)
}

pub fn dtw_distances<T: AsRef<[f64]>>(
    query: &[f64],
    targets: &[T],
    options: Option<&DtwOptions>,
) -> Result<Vec<f64>> {
    let (window, distance, cutoff) = options.copied().unwrap_or_default().native();
    let targets = targets.iter().map(AsRef::as_ref).collect::<Vec<_>>();
    ffi::dtw_distances(query, &targets, window, distance, cutoff)
}

pub fn dtw_integers(query: &[i64], target: &[i64], options: Option<&DtwOptions>) -> Result<f64> {
    let query = query.iter().map(|&value| value as f64).collect::<Vec<_>>();
    let target = target.iter().map(|&value| value as f64).collect::<Vec<_>>();
    let default;
    let options = if let Some(options) = options {
        options
    } else {
        default = DtwOptions {
            distance: DtwDistance::L1,
            ..DtwOptions::default()
        };
        &default
    };
    dtw(&query, &target, Some(options))
}

pub fn dtw_integer_distances<T: AsRef<[i64]>>(
    query: &[i64],
    targets: &[T],
    options: Option<&DtwOptions>,
) -> Result<Vec<f64>> {
    let query = query.iter().map(|&value| value as f64).collect::<Vec<_>>();
    let targets = targets
        .iter()
        .map(|target| {
            target
                .as_ref()
                .iter()
                .map(|&value| value as f64)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let default;
    let options = if let Some(options) = options {
        options
    } else {
        default = DtwOptions {
            distance: DtwDistance::L1,
            ..DtwOptions::default()
        };
        &default
    };
    dtw_distances(&query, &targets, Some(options))
}
