use crate::error::{Error, Result};
use crate::ffi::{self, NativeScoreOptions};

/// Native scorer identifiers shared with Python and R.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Scorer {
    Levenshtein = 0,
    LevenshteinNormalized = 1,
    DamerauLevenshtein = 2,
    DamerauLevenshteinNormalized = 3,
    Hamming = 4,
    HammingNormalized = 5,
    Jaro = 6,
    JaroWinkler = 7,
    Indel = 8,
    IndelNormalized = 9,
    TrueDamerauLevenshtein = 10,
    TrueDamerauLevenshteinNormalized = 11,
    SmithWaterman = 12,
    SmithWatermanNormalized = 13,
    NeedlemanWunsch = 14,
    NeedlemanWunschNormalized = 15,
}

impl Scorer {
    pub fn parse(name: &str) -> Result<Self> {
        let canonical = name
            .to_ascii_lowercase()
            .replace('-', "_")
            .strip_prefix("stride_")
            .unwrap_or(&name.to_ascii_lowercase().replace('-', "_"))
            .to_owned();
        match canonical.as_str() {
            "0" | "levenshtein" | "levenshtein_score" => Ok(Self::Levenshtein),
            "1" | "levenshtein_normalized" | "levenshtein_normalized_score" => {
                Ok(Self::LevenshteinNormalized)
            }
            "2" | "osa" | "damerau_levenshtein" | "damerau_levenshtein_score" => {
                Ok(Self::DamerauLevenshtein)
            }
            "3"
            | "osa_normalized"
            | "damerau_levenshtein_normalized"
            | "damerau_levenshtein_normalized_score" => Ok(Self::DamerauLevenshteinNormalized),
            "4" | "hamming" | "hamming_score" => Ok(Self::Hamming),
            "5" | "hamming_normalized" | "hamming_normalized_score" => Ok(Self::HammingNormalized),
            "6" | "jaro" | "jaro_similarity" => Ok(Self::Jaro),
            "7" | "jaro_winkler" | "jaro_winkler_similarity" => Ok(Self::JaroWinkler),
            "8" | "indel" | "indel_score" => Ok(Self::Indel),
            "9" | "indel_normalized" | "indel_normalized_score" => Ok(Self::IndelNormalized),
            "10" | "true_damerau_levenshtein" | "true_damerau_levenshtein_score" => {
                Ok(Self::TrueDamerauLevenshtein)
            }
            "11"
            | "true_damerau_levenshtein_normalized"
            | "true_damerau_levenshtein_normalized_score" => {
                Ok(Self::TrueDamerauLevenshteinNormalized)
            }
            "12" | "sw" | "local" | "smith_waterman" | "smith_waterman_score" => {
                Ok(Self::SmithWaterman)
            }
            "13" | "smith_waterman_normalized" | "smith_waterman_normalized_score" => {
                Ok(Self::SmithWatermanNormalized)
            }
            "14" | "nw" | "global" | "needleman_wunsch" | "needleman_wunsch_score" => {
                Ok(Self::NeedlemanWunsch)
            }
            "15" | "needleman_wunsch_normalized" | "needleman_wunsch_normalized_score" => {
                Ok(Self::NeedlemanWunschNormalized)
            }
            _ => Err(Error::new(format!("unknown scorer {name:?}"))),
        }
    }

    pub const fn is_similarity(self) -> bool {
        !matches!(
            self,
            Self::Levenshtein
                | Self::DamerauLevenshtein
                | Self::Hamming
                | Self::Indel
                | Self::TrueDamerauLevenshtein
        )
    }

    pub const fn is_normalized(self) -> bool {
        matches!(
            self,
            Self::LevenshteinNormalized
                | Self::DamerauLevenshteinNormalized
                | Self::HammingNormalized
                | Self::Jaro
                | Self::JaroWinkler
                | Self::IndelNormalized
                | Self::TrueDamerauLevenshteinNormalized
                | Self::SmithWatermanNormalized
                | Self::NeedlemanWunschNormalized
        )
    }

    pub const fn is_integral(self) -> bool {
        matches!(
            self,
            Self::Levenshtein
                | Self::DamerauLevenshtein
                | Self::Hamming
                | Self::Indel
                | Self::TrueDamerauLevenshtein
                | Self::SmithWaterman
                | Self::NeedlemanWunsch
        )
    }
}

/// Alignment and Jaro-Winkler parameters used by generic scoring operations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScoreOptions {
    pub match_score: i64,
    pub mismatch_score: i64,
    pub gap_open_score: i64,
    pub gap_extend_score: i64,
    pub prefix_weight: f64,
    pub prefix_threshold: f64,
    pub prefix_cap: usize,
}

impl Default for ScoreOptions {
    fn default() -> Self {
        Self {
            match_score: 2,
            mismatch_score: -1,
            gap_open_score: -1,
            gap_extend_score: -1,
            prefix_weight: 0.1,
            prefix_threshold: 0.7,
            prefix_cap: 4,
        }
    }
}

impl ScoreOptions {
    pub(crate) fn native(self) -> Result<NativeScoreOptions> {
        if !self.prefix_weight.is_finite() || self.prefix_weight < 0.0 {
            return Err(Error::new("prefix_weight must be finite and non-negative"));
        }
        if !self.prefix_threshold.is_finite() || !(0.0..=1.0).contains(&self.prefix_threshold) {
            return Err(Error::new("prefix_threshold must be between 0 and 1"));
        }
        Ok(NativeScoreOptions {
            match_score: self.match_score,
            mismatch_score: self.mismatch_score,
            gap_open_score: self.gap_open_score,
            gap_extend_score: self.gap_extend_score,
            prefix_weight: self.prefix_weight,
            prefix_threshold: self.prefix_threshold,
            prefix_cap: self.prefix_cap,
        })
    }
}

pub fn score(
    query: &str,
    target: &str,
    scorer: Scorer,
    options: Option<&ScoreOptions>,
) -> Result<f64> {
    ffi::score(
        scorer as i32,
        query,
        target,
        options.copied().unwrap_or_default().native()?,
    )
}

pub(crate) fn integer_score(
    query: &str,
    target: &str,
    scorer: Scorer,
    options: Option<&ScoreOptions>,
) -> Result<i64> {
    integer_value(score(query, target, scorer, options)?)
}

fn integer_value(value: f64) -> Result<i64> {
    if !value.is_finite()
        || value.fract() != 0.0
        || value < i64::MIN as f64
        || value > i64::MAX as f64
    {
        return Err(Error::new("native integer score is out of range"));
    }
    Ok(value as i64)
}

fn similarity_cutoff(query: &str, target: &str, scorer: Scorer, cutoff: f64) -> Result<f64> {
    if !cutoff.is_finite() || !(0.0..=1.0).contains(&cutoff) {
        return Err(Error::new("score cutoff must be between 0 and 1"));
    }
    ffi::score_cutoff(scorer as i32, query, target, None, Some(cutoff))
}

pub fn levenshtein_score(query: &str, target: &str) -> Result<i64> {
    integer_score(query, target, Scorer::Levenshtein, None)
}

pub fn levenshtein_score_cutoff(query: &str, target: &str, cutoff: i64) -> Result<i64> {
    if cutoff < 0 {
        return Err(Error::new("score cutoff must be non-negative"));
    }
    integer_value(ffi::score_cutoff(
        Scorer::Levenshtein as i32,
        query,
        target,
        Some(cutoff),
        None,
    )?)
}

pub fn levenshtein_normalized_score(query: &str, target: &str) -> Result<f64> {
    score(query, target, Scorer::LevenshteinNormalized, None)
}

pub fn levenshtein_normalized_score_cutoff(query: &str, target: &str, cutoff: f64) -> Result<f64> {
    similarity_cutoff(query, target, Scorer::LevenshteinNormalized, cutoff)
}

pub fn damerau_levenshtein_score(query: &str, target: &str) -> Result<i64> {
    integer_score(query, target, Scorer::DamerauLevenshtein, None)
}

pub fn damerau_levenshtein_normalized_score(query: &str, target: &str) -> Result<f64> {
    score(query, target, Scorer::DamerauLevenshteinNormalized, None)
}

pub fn true_damerau_levenshtein_score(query: &str, target: &str) -> Result<i64> {
    integer_score(query, target, Scorer::TrueDamerauLevenshtein, None)
}

pub fn true_damerau_levenshtein_normalized_score(query: &str, target: &str) -> Result<f64> {
    score(
        query,
        target,
        Scorer::TrueDamerauLevenshteinNormalized,
        None,
    )
}

pub fn indel_score(query: &str, target: &str) -> Result<i64> {
    integer_score(query, target, Scorer::Indel, None)
}

pub fn indel_score_cutoff(query: &str, target: &str, cutoff: i64) -> Result<i64> {
    if cutoff < 0 {
        return Err(Error::new("score cutoff must be non-negative"));
    }
    integer_value(ffi::score_cutoff(
        Scorer::Indel as i32,
        query,
        target,
        Some(cutoff),
        None,
    )?)
}

pub fn indel_normalized_score(query: &str, target: &str) -> Result<f64> {
    score(query, target, Scorer::IndelNormalized, None)
}

pub fn indel_normalized_score_cutoff(query: &str, target: &str, cutoff: f64) -> Result<f64> {
    similarity_cutoff(query, target, Scorer::IndelNormalized, cutoff)
}

pub fn hamming_score(query: &str, target: &str) -> Result<i64> {
    integer_score(query, target, Scorer::Hamming, None)
}

pub fn hamming_normalized_score(query: &str, target: &str) -> Result<f64> {
    score(query, target, Scorer::HammingNormalized, None)
}

pub fn jaro_similarity(query: &str, target: &str) -> Result<f64> {
    score(query, target, Scorer::Jaro, None)
}

pub fn jaro_winkler_similarity(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<f64> {
    score(query, target, Scorer::JaroWinkler, options)
}

pub fn smith_waterman_score(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<i64> {
    integer_score(query, target, Scorer::SmithWaterman, options)
}

pub fn smith_waterman_farrar_score(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<i64> {
    smith_waterman_score(query, target, options)
}

pub fn smith_waterman_normalized_score(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<f64> {
    score(query, target, Scorer::SmithWatermanNormalized, options)
}

pub fn smith_waterman_farrar_normalized_score(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<f64> {
    smith_waterman_normalized_score(query, target, options)
}

pub fn needleman_wunsch_score(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<i64> {
    integer_score(query, target, Scorer::NeedlemanWunsch, options)
}

pub fn needleman_wunsch_normalized_score(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<f64> {
    score(query, target, Scorer::NeedlemanWunschNormalized, options)
}

// R's low-level scalar spellings.
pub fn stride_levenshtein(query: &str, target: &str) -> Result<i64> {
    levenshtein_score(query, target)
}
pub fn stride_levenshtein_similarity(query: &str, target: &str) -> Result<f64> {
    levenshtein_normalized_score(query, target)
}
pub fn stride_osa(query: &str, target: &str) -> Result<i64> {
    damerau_levenshtein_score(query, target)
}
pub fn stride_osa_similarity(query: &str, target: &str) -> Result<f64> {
    damerau_levenshtein_normalized_score(query, target)
}
pub fn stride_true_damerau_levenshtein(query: &str, target: &str) -> Result<i64> {
    true_damerau_levenshtein_score(query, target)
}
pub fn stride_true_damerau_levenshtein_similarity(query: &str, target: &str) -> Result<f64> {
    true_damerau_levenshtein_normalized_score(query, target)
}
pub fn stride_indel(query: &str, target: &str) -> Result<i64> {
    indel_score(query, target)
}
pub fn stride_indel_similarity(query: &str, target: &str) -> Result<f64> {
    indel_normalized_score(query, target)
}
pub fn stride_hamming(query: &str, target: &str) -> Result<i64> {
    hamming_score(query, target)
}
pub fn stride_hamming_similarity(query: &str, target: &str) -> Result<f64> {
    hamming_normalized_score(query, target)
}
pub fn stride_jaro(query: &str, target: &str) -> Result<f64> {
    jaro_similarity(query, target)
}
pub fn stride_jaro_winkler(query: &str, target: &str) -> Result<f64> {
    jaro_winkler_similarity(query, target, None)
}
pub fn stride_smith_waterman(query: &str, target: &str) -> Result<i64> {
    smith_waterman_score(query, target, None)
}
pub fn stride_needleman_wunsch(query: &str, target: &str) -> Result<i64> {
    needleman_wunsch_score(query, target, None)
}
pub fn stride_smith_waterman_affine(
    query: &str,
    target: &str,
    options: &ScoreOptions,
) -> Result<i64> {
    smith_waterman_score(query, target, Some(options))
}
pub fn stride_needleman_wunsch_affine(
    query: &str,
    target: &str,
    options: &ScoreOptions,
) -> Result<i64> {
    needleman_wunsch_score(query, target, Some(options))
}
