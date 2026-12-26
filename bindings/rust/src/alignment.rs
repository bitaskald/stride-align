use crate::error::Result;
use crate::ffi::{self, RawAlignmentPath};
use crate::{
    needleman_wunsch_scores, smith_waterman_farrar_scores, smith_waterman_scores, ScoreOptions,
};

/// Alignment traceback metadata using zero-based, half-open coordinates.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AlignmentPath {
    pub score: i64,
    pub query_start: usize,
    pub query_end: usize,
    pub target_start: usize,
    pub target_end: usize,
    pub operations: String,
    pub cigar: String,
    pub matches: usize,
    pub mismatches: usize,
    pub insertions: usize,
    pub deletions: usize,
    pub aligned_length: usize,
}

/// An [`AlignmentPath`] plus materialized aligned strings.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AlignmentResult {
    pub path: AlignmentPath,
    pub aligned_query: String,
    pub aligned_target: String,
}

impl AlignmentResult {
    pub fn into_path(self) -> AlignmentPath {
        self.path
    }
}

pub(crate) fn result_from_raw(raw: RawAlignmentPath) -> AlignmentResult {
    AlignmentResult {
        path: AlignmentPath {
            score: raw.score,
            query_start: raw.query_start,
            query_end: raw.query_end,
            target_start: raw.target_start,
            target_end: raw.target_end,
            operations: raw.operations,
            cigar: raw.cigar,
            matches: raw.matches,
            mismatches: raw.mismatches,
            insertions: raw.insertions,
            deletions: raw.deletions,
            aligned_length: raw.aligned_length,
        },
        aligned_query: raw.aligned_query,
        aligned_target: raw.aligned_target,
    }
}

pub fn smith_waterman_path(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<AlignmentResult> {
    Ok(result_from_raw(ffi::alignment_path(
        true,
        query,
        target,
        options.copied().unwrap_or_default().native()?,
    )?))
}

pub fn smith_waterman_path_info(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<AlignmentPath> {
    Ok(smith_waterman_path(query, target, options)?.path)
}

pub fn needleman_wunsch_path(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<AlignmentResult> {
    Ok(result_from_raw(ffi::alignment_path(
        false,
        query,
        target,
        options.copied().unwrap_or_default().native()?,
    )?))
}

pub fn needleman_wunsch_path_info(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<AlignmentPath> {
    Ok(needleman_wunsch_path(query, target, options)?.path)
}

pub fn smith_waterman_cigar(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<String> {
    Ok(smith_waterman_path_info(query, target, options)?.cigar)
}

pub fn smith_waterman_trace_cigar(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<String> {
    smith_waterman_cigar(query, target, options)
}

pub fn smith_waterman_trade_cigar(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<String> {
    smith_waterman_cigar(query, target, options)
}

pub fn needleman_wunsch_cigar(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<String> {
    Ok(needleman_wunsch_path_info(query, target, options)?.cigar)
}

pub fn needleman_wunsch_trace_cigar(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<String> {
    needleman_wunsch_cigar(query, target, options)
}

pub fn needleman_wunsch_trade_cigar(
    query: &str,
    target: &str,
    options: Option<&ScoreOptions>,
) -> Result<String> {
    needleman_wunsch_cigar(query, target, options)
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum AlignmentVariant {
    #[default]
    SmithWaterman,
    NeedlemanWunsch,
    SmithWatermanFarrar,
}

/// Reusable one-query alignment batch scorer, corresponding to R's `Scores`.
#[derive(Clone, Copy, Debug)]
pub struct Scores<'a> {
    pub query: &'a str,
    pub variant: AlignmentVariant,
    pub options: ScoreOptions,
}

impl<'a> Scores<'a> {
    pub fn new(query: &'a str, variant: AlignmentVariant, options: Option<&ScoreOptions>) -> Self {
        Self {
            query,
            variant,
            options: options.copied().unwrap_or_default(),
        }
    }

    pub fn compare<S: AsRef<str>>(&self, targets: &[S]) -> Result<Vec<f64>> {
        match self.variant {
            AlignmentVariant::SmithWaterman => {
                smith_waterman_scores(self.query, targets, Some(&self.options))
            }
            AlignmentVariant::NeedlemanWunsch => {
                needleman_wunsch_scores(self.query, targets, Some(&self.options))
            }
            AlignmentVariant::SmithWatermanFarrar => {
                smith_waterman_farrar_scores(self.query, targets, Some(&self.options))
            }
        }
    }
}
