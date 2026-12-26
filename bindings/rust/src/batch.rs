use crate::error::{Error, Result};
use crate::ffi;
use crate::score::{ScoreOptions, Scorer};

/// One ranked target from a one-to-many comparison. `index` is zero-based.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub target: String,
    pub score: f64,
    pub index: usize,
}

/// One ranked cell from a query-by-target matrix. Indices are zero-based.
#[derive(Clone, Debug, PartialEq)]
pub struct PairMatch {
    pub query: String,
    pub target: String,
    pub score: f64,
    pub query_index: usize,
    pub target_index: usize,
}

/// Independent top-k matches for one query.
#[derive(Clone, Debug, PartialEq)]
pub struct QueryMatches {
    pub query: String,
    pub index: usize,
    pub matches: Vec<Match>,
}

fn refs<S: AsRef<str>>(values: &[S]) -> Vec<&str> {
    values.iter().map(AsRef::as_ref).collect()
}

pub fn scores<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    scorer: Scorer,
    options: Option<&ScoreOptions>,
) -> Result<Vec<f64>> {
    let targets = refs(targets);
    ffi::scores(
        scorer as i32,
        query,
        &targets,
        options.copied().unwrap_or_default().native()?,
    )
}

pub fn top_k<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    scorer: Scorer,
    k: usize,
    options: Option<&ScoreOptions>,
) -> Result<Vec<Match>> {
    let target_refs = refs(targets);
    ffi::top_k(
        scorer as i32,
        query,
        &target_refs,
        k,
        options.copied().unwrap_or_default().native()?,
        true,
    )?
    .into_iter()
    .map(|value| {
        let target = targets
            .get(value.index)
            .ok_or_else(|| Error::new("native top-k index is out of range"))?;
        Ok(Match {
            target: target.as_ref().to_owned(),
            score: value.score,
            index: value.index,
        })
    })
    .collect()
}

pub fn best<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    scorer: Scorer,
    options: Option<&ScoreOptions>,
) -> Result<Option<Match>> {
    Ok(top_k(query, targets, scorer, 1, options)?
        .into_iter()
        .next())
}

pub fn extract<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    scorer: Scorer,
    k: usize,
    options: Option<&ScoreOptions>,
) -> Result<Vec<Match>> {
    top_k(query, targets, scorer, k, options)
}

pub fn extract_best<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    scorer: Scorer,
    options: Option<&ScoreOptions>,
) -> Result<Option<Match>> {
    best(query, targets, scorer, options)
}

pub fn cdist<Q: AsRef<str>, T: AsRef<str>>(
    queries: &[Q],
    targets: &[T],
    scorer: Scorer,
    options: Option<&ScoreOptions>,
) -> Result<Vec<Vec<f64>>> {
    let queries = refs(queries);
    let targets = refs(targets);
    ffi::cdist(
        scorer as i32,
        &queries,
        &targets,
        options.copied().unwrap_or_default().native()?,
    )
}

pub fn cdist_above_threshold<Q: AsRef<str>, T: AsRef<str>>(
    queries: &[Q],
    targets: &[T],
    scorer: Scorer,
    threshold: f64,
    options: Option<&ScoreOptions>,
) -> Result<Vec<PairMatch>> {
    if !threshold.is_finite() {
        return Err(Error::new("threshold must be finite"));
    }
    if !scorer.is_normalized() {
        return Err(Error::new(
            "cdist_above_threshold requires a normalized or similarity scorer",
        ));
    }
    let query_refs = refs(queries);
    let target_refs = refs(targets);
    ffi::cdist_above_threshold(
        scorer as i32,
        &query_refs,
        &target_refs,
        threshold,
        options.copied().unwrap_or_default().native()?,
    )?
    .into_iter()
    .map(|value| pair_match(queries, targets, value))
    .collect()
}

pub fn cdist_top_k<Q: AsRef<str>, T: AsRef<str>>(
    queries: &[Q],
    targets: &[T],
    scorer: Scorer,
    k: usize,
    reject_duplicates: bool,
    options: Option<&ScoreOptions>,
) -> Result<Vec<PairMatch>> {
    if !scorer.is_normalized() {
        return Err(Error::new(
            "cdist_top_k requires a normalized or similarity scorer",
        ));
    }
    let query_refs = refs(queries);
    let target_refs = refs(targets);
    ffi::cdist_top_k(
        scorer as i32,
        &query_refs,
        &target_refs,
        k,
        reject_duplicates,
        options.copied().unwrap_or_default().native()?,
    )?
    .into_iter()
    .map(|value| pair_match(queries, targets, value))
    .collect()
}

pub(crate) fn pair_match<Q: AsRef<str>, T: AsRef<str>>(
    queries: &[Q],
    targets: &[T],
    value: ffi::RawPairMatch,
) -> Result<PairMatch> {
    let query = queries
        .get(value.query_index)
        .ok_or_else(|| Error::new("native query index is out of range"))?;
    let target = targets
        .get(value.target_index)
        .ok_or_else(|| Error::new("native target index is out of range"))?;
    Ok(PairMatch {
        query: query.as_ref().to_owned(),
        target: target.as_ref().to_owned(),
        score: value.score,
        query_index: value.query_index,
        target_index: value.target_index,
    })
}

pub fn cdist_top_k_per_query<Q: AsRef<str>, T: AsRef<str>>(
    queries: &[Q],
    targets: &[T],
    scorer: Scorer,
    k: usize,
    options: Option<&ScoreOptions>,
) -> Result<Vec<QueryMatches>> {
    let query_refs = refs(queries);
    let target_refs = refs(targets);
    let groups = ffi::cdist_top_k_per_query(
        scorer as i32,
        &query_refs,
        &target_refs,
        k,
        options.copied().unwrap_or_default().native()?,
    )?;
    if groups.len() != queries.len() {
        return Err(Error::new("native per-query top-k group count is invalid"));
    }
    groups
        .into_iter()
        .enumerate()
        .map(|(query_index, values)| {
            let matches = values
                .into_iter()
                .map(|value| {
                    let target = targets
                        .get(value.index)
                        .ok_or_else(|| Error::new("native target index is out of range"))?;
                    Ok(Match {
                        target: target.as_ref().to_owned(),
                        score: value.score,
                        index: value.index,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(QueryMatches {
                query: queries[query_index].as_ref().to_owned(),
                index: query_index,
                matches,
            })
        })
        .collect()
}

fn cutoff_distances(
    query: &str,
    targets: &[&str],
    scorer: Scorer,
    cutoff: i64,
) -> Result<Vec<f64>> {
    if cutoff < 0 {
        return Err(Error::new("score cutoff must be non-negative"));
    }
    ffi::scores_cutoff(scorer as i32, query, targets, Some(cutoff), None)
}

fn cutoff_similarities(
    query: &str,
    targets: &[&str],
    scorer: Scorer,
    cutoff: f64,
) -> Result<Vec<f64>> {
    if !cutoff.is_finite() || !(0.0..=1.0).contains(&cutoff) {
        return Err(Error::new("score cutoff must be between 0 and 1"));
    }
    ffi::scores_cutoff(scorer as i32, query, targets, None, Some(cutoff))
}

macro_rules! simple_scores {
    ($name:ident, $scorer:expr) => {
        pub fn $name<S: AsRef<str>>(query: &str, targets: &[S]) -> Result<Vec<f64>> {
            scores(query, targets, $scorer, None)
        }
    };
}

simple_scores!(levenshtein_scores, Scorer::Levenshtein);
simple_scores!(levenshtein_normalized_scores, Scorer::LevenshteinNormalized);
simple_scores!(damerau_levenshtein_scores, Scorer::DamerauLevenshtein);
simple_scores!(
    damerau_levenshtein_normalized_scores,
    Scorer::DamerauLevenshteinNormalized
);
simple_scores!(
    true_damerau_levenshtein_scores,
    Scorer::TrueDamerauLevenshtein
);
simple_scores!(
    true_damerau_levenshtein_normalized_scores,
    Scorer::TrueDamerauLevenshteinNormalized
);
simple_scores!(indel_scores, Scorer::Indel);
simple_scores!(indel_normalized_scores, Scorer::IndelNormalized);
simple_scores!(hamming_scores, Scorer::Hamming);
simple_scores!(hamming_normalized_scores, Scorer::HammingNormalized);
simple_scores!(jaro_similarities, Scorer::Jaro);

pub fn levenshtein_scores_cutoff<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    cutoff: i64,
) -> Result<Vec<f64>> {
    cutoff_distances(query, &refs(targets), Scorer::Levenshtein, cutoff)
}

pub fn levenshtein_normalized_scores_cutoff<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    cutoff: f64,
) -> Result<Vec<f64>> {
    cutoff_similarities(query, &refs(targets), Scorer::LevenshteinNormalized, cutoff)
}

pub fn indel_scores_cutoff<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    cutoff: i64,
) -> Result<Vec<f64>> {
    cutoff_distances(query, &refs(targets), Scorer::Indel, cutoff)
}

pub fn indel_normalized_scores_cutoff<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    cutoff: f64,
) -> Result<Vec<f64>> {
    cutoff_similarities(query, &refs(targets), Scorer::IndelNormalized, cutoff)
}

pub fn jaro_winkler_similarities<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    options: Option<&ScoreOptions>,
) -> Result<Vec<f64>> {
    scores(query, targets, Scorer::JaroWinkler, options)
}

pub fn smith_waterman_scores<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    options: Option<&ScoreOptions>,
) -> Result<Vec<f64>> {
    scores(query, targets, Scorer::SmithWaterman, options)
}

pub fn smith_waterman_farrar_scores<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    options: Option<&ScoreOptions>,
) -> Result<Vec<f64>> {
    smith_waterman_scores(query, targets, options)
}

pub fn smith_waterman_normalized_scores<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    options: Option<&ScoreOptions>,
) -> Result<Vec<f64>> {
    scores(query, targets, Scorer::SmithWatermanNormalized, options)
}

pub fn smith_waterman_farrar_normalized_scores<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    options: Option<&ScoreOptions>,
) -> Result<Vec<f64>> {
    smith_waterman_normalized_scores(query, targets, options)
}

pub fn needleman_wunsch_scores<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    options: Option<&ScoreOptions>,
) -> Result<Vec<f64>> {
    scores(query, targets, Scorer::NeedlemanWunsch, options)
}

pub fn needleman_wunsch_normalized_scores<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    options: Option<&ScoreOptions>,
) -> Result<Vec<f64>> {
    scores(query, targets, Scorer::NeedlemanWunschNormalized, options)
}

macro_rules! simple_rankers {
    ($top:ident, $best:ident, $scorer:expr) => {
        pub fn $top<S: AsRef<str>>(query: &str, targets: &[S], k: usize) -> Result<Vec<Match>> {
            top_k(query, targets, $scorer, k, None)
        }
        pub fn $best<S: AsRef<str>>(query: &str, targets: &[S]) -> Result<Option<Match>> {
            best(query, targets, $scorer, None)
        }
    };
}

simple_rankers!(levenshtein_top_k, levenshtein_best, Scorer::Levenshtein);
simple_rankers!(
    levenshtein_normalized_top_k,
    levenshtein_normalized_best,
    Scorer::LevenshteinNormalized
);
simple_rankers!(
    damerau_levenshtein_top_k,
    damerau_levenshtein_best,
    Scorer::DamerauLevenshtein
);
simple_rankers!(
    damerau_levenshtein_normalized_top_k,
    damerau_levenshtein_normalized_best,
    Scorer::DamerauLevenshteinNormalized
);
simple_rankers!(
    true_damerau_levenshtein_top_k,
    true_damerau_levenshtein_best,
    Scorer::TrueDamerauLevenshtein
);
simple_rankers!(
    true_damerau_levenshtein_normalized_top_k,
    true_damerau_levenshtein_normalized_best,
    Scorer::TrueDamerauLevenshteinNormalized
);
simple_rankers!(indel_top_k, indel_best, Scorer::Indel);
simple_rankers!(
    indel_normalized_top_k,
    indel_normalized_best,
    Scorer::IndelNormalized
);
simple_rankers!(hamming_top_k, hamming_best, Scorer::Hamming);
simple_rankers!(
    hamming_normalized_top_k,
    hamming_normalized_best,
    Scorer::HammingNormalized
);
simple_rankers!(jaro_top_k, jaro_best, Scorer::Jaro);

pub fn jaro_winkler_top_k<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    k: usize,
    options: Option<&ScoreOptions>,
) -> Result<Vec<Match>> {
    top_k(query, targets, Scorer::JaroWinkler, k, options)
}

pub fn jaro_winkler_best<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    options: Option<&ScoreOptions>,
) -> Result<Option<Match>> {
    best(query, targets, Scorer::JaroWinkler, options)
}

pub fn smith_waterman_top_k<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    k: usize,
    options: Option<&ScoreOptions>,
) -> Result<Vec<Match>> {
    top_k(query, targets, Scorer::SmithWaterman, k, options)
}

pub fn smith_waterman_best<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    options: Option<&ScoreOptions>,
) -> Result<Option<Match>> {
    best(query, targets, Scorer::SmithWaterman, options)
}

/// Reusable one-query Levenshtein facade.
#[derive(Clone, Copy, Debug)]
pub struct LevenshteinScorer<'a> {
    pub query: &'a str,
}

impl<'a> LevenshteinScorer<'a> {
    pub const fn new(query: &'a str) -> Self {
        Self { query }
    }

    pub fn distance(&self, target: &str) -> Result<i64> {
        crate::levenshtein_score(self.query, target)
    }

    pub fn normalized_distance(&self, target: &str) -> Result<f64> {
        crate::levenshtein_normalized_score(self.query, target)
    }

    pub fn distances<S: AsRef<str>>(&self, targets: &[S]) -> Result<Vec<f64>> {
        levenshtein_scores(self.query, targets)
    }

    pub fn normalized_distances<S: AsRef<str>>(&self, targets: &[S]) -> Result<Vec<f64>> {
        levenshtein_normalized_scores(self.query, targets)
    }
}
