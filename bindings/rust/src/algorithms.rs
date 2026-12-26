use crate::error::{Error, Result};
use crate::ffi;

const PAIR_LCS_LENGTH: i32 = 0;
const PAIR_LCS_SUBSTRING_LENGTH: i32 = 1;
const PAIR_JACCARD: i32 = 2;
const PAIR_DICE: i32 = 3;
const PAIR_COSINE: i32 = 4;
const PAIR_OVERLAP: i32 = 5;
const PAIR_RATCLIFF_OBERSHELP: i32 = 6;
const PAIR_PARTIAL_RATIO: i32 = 7;
const PAIR_TOKEN_SORT_RATIO: i32 = 8;
const PAIR_TOKEN_SET_RATIO: i32 = 9;
const PAIR_PARTIAL_TOKEN_SORT_RATIO: i32 = 10;
const PAIR_PARTIAL_TOKEN_SET_RATIO: i32 = 11;
const PAIR_WRATIO: i32 = 12;
const PAIR_MONGE_ELKAN: i32 = 13;

fn integer_pair(operation: i32, query: &str, target: &str) -> Result<usize> {
    let value = ffi::pair_number(operation, query, target, 0, "", false)?;
    if !value.is_finite() || value < 0.0 || value.fract() != 0.0 || value > usize::MAX as f64 {
        return Err(Error::new("native length result is out of range"));
    }
    Ok(value as usize)
}

pub fn lcs_length(query: &str, target: &str) -> Result<usize> {
    integer_pair(PAIR_LCS_LENGTH, query, target)
}

pub fn lcs_substring_length(query: &str, target: &str) -> Result<usize> {
    integer_pair(PAIR_LCS_SUBSTRING_LENGTH, query, target)
}

pub fn lcs_substring(query: &str, target: &str) -> Result<String> {
    ffi::lcs_substring(query, target)
}

pub fn lcs_lengths<S: AsRef<str>>(query: &str, targets: &[S]) -> Result<Vec<f64>> {
    pair_similarities(query, targets, PAIR_LCS_LENGTH, 0)
}

pub fn lcs_substring_lengths<S: AsRef<str>>(query: &str, targets: &[S]) -> Result<Vec<f64>> {
    pair_similarities(query, targets, PAIR_LCS_SUBSTRING_LENGTH, 0)
}

pub fn lcs_substrings<S: AsRef<str>>(query: &str, targets: &[S]) -> Result<Vec<String>> {
    let targets = targets.iter().map(AsRef::as_ref).collect::<Vec<_>>();
    ffi::lcs_substrings(query, &targets)
}

fn ngram(operation: i32, query: &str, target: &str, n: usize) -> Result<f64> {
    ffi::pair_number(operation, query, target, n, "", false)
}

pub fn jaccard(query: &str, target: &str, n: usize) -> Result<f64> {
    ngram(PAIR_JACCARD, query, target, n)
}

pub fn dice(query: &str, target: &str, n: usize) -> Result<f64> {
    ngram(PAIR_DICE, query, target, n)
}

pub fn cosine(query: &str, target: &str, n: usize) -> Result<f64> {
    ngram(PAIR_COSINE, query, target, n)
}

pub fn overlap(query: &str, target: &str, n: usize) -> Result<f64> {
    ngram(PAIR_OVERLAP, query, target, n)
}

pub fn ratcliff_obershelp_similarity(query: &str, target: &str) -> Result<f64> {
    ffi::pair_number(PAIR_RATCLIFF_OBERSHELP, query, target, 0, "", false)
}

fn ratio(operation: i32, query: &str, target: &str) -> Result<f64> {
    if operation == PAIR_WRATIO && query.is_empty() && target.is_empty() {
        return Ok(1.0);
    }
    ffi::pair_number(operation, query, target, 0, "", false)
}

pub fn partial_ratio(query: &str, target: &str) -> Result<f64> {
    ratio(PAIR_PARTIAL_RATIO, query, target)
}

pub fn token_sort_ratio(query: &str, target: &str) -> Result<f64> {
    ratio(PAIR_TOKEN_SORT_RATIO, query, target)
}

pub fn token_set_ratio(query: &str, target: &str) -> Result<f64> {
    ratio(PAIR_TOKEN_SET_RATIO, query, target)
}

pub fn partial_token_sort_ratio(query: &str, target: &str) -> Result<f64> {
    ratio(PAIR_PARTIAL_TOKEN_SORT_RATIO, query, target)
}

pub fn partial_token_set_ratio(query: &str, target: &str) -> Result<f64> {
    ratio(PAIR_PARTIAL_TOKEN_SET_RATIO, query, target)
}

#[allow(non_snake_case)]
pub fn WRatio(query: &str, target: &str) -> Result<f64> {
    ratio(PAIR_WRATIO, query, target)
}

fn with_processor<F>(operation: i32, query: &str, target: &str, processor: F) -> Result<f64>
where
    F: Fn(&str) -> Result<String>,
{
    let query = processor(query)?;
    let target = processor(target)?;
    ratio(operation, &query, &target)
}

pub fn partial_ratio_with_processor<F>(query: &str, target: &str, processor: F) -> Result<f64>
where
    F: Fn(&str) -> Result<String>,
{
    with_processor(PAIR_PARTIAL_RATIO, query, target, processor)
}

pub fn token_sort_ratio_with_processor<F>(query: &str, target: &str, processor: F) -> Result<f64>
where
    F: Fn(&str) -> Result<String>,
{
    with_processor(PAIR_TOKEN_SORT_RATIO, query, target, processor)
}

pub fn token_set_ratio_with_processor<F>(query: &str, target: &str, processor: F) -> Result<f64>
where
    F: Fn(&str) -> Result<String>,
{
    with_processor(PAIR_TOKEN_SET_RATIO, query, target, processor)
}

pub fn partial_token_sort_ratio_with_processor<F>(
    query: &str,
    target: &str,
    processor: F,
) -> Result<f64>
where
    F: Fn(&str) -> Result<String>,
{
    with_processor(PAIR_PARTIAL_TOKEN_SORT_RATIO, query, target, processor)
}

pub fn partial_token_set_ratio_with_processor<F>(
    query: &str,
    target: &str,
    processor: F,
) -> Result<f64>
where
    F: Fn(&str) -> Result<String>,
{
    with_processor(PAIR_PARTIAL_TOKEN_SET_RATIO, query, target, processor)
}

pub fn wratio_with_processor<F>(query: &str, target: &str, processor: F) -> Result<f64>
where
    F: Fn(&str) -> Result<String>,
{
    with_processor(PAIR_WRATIO, query, target, processor)
}

pub fn monge_elkan(query: &str, target: &str, inner: &str, symmetric: bool) -> Result<f64> {
    ffi::pair_number(
        PAIR_MONGE_ELKAN,
        query,
        target,
        0,
        if inner.is_empty() { "jaro" } else { inner },
        symmetric,
    )
}

pub fn monge_elkan_with<F>(query: &str, target: &str, inner: F, symmetric: bool) -> Result<f64>
where
    F: Fn(&str, &str) -> Result<f64>,
{
    let left = query.split_whitespace().collect::<Vec<_>>();
    let right = target.split_whitespace().collect::<Vec<_>>();
    if left.is_empty() && right.is_empty() {
        return Ok(1.0);
    }
    if left.is_empty() || right.is_empty() {
        return Ok(0.0);
    }
    let direction = |from: &[&str], to: &[&str]| -> Result<f64> {
        let mut total = 0.0;
        for token in from {
            let mut best = 0.0f64;
            for candidate in to {
                let value = inner(token, candidate)?;
                if !value.is_finite() {
                    return Err(Error::new("inner similarity returned a non-finite value"));
                }
                best = best.max(value);
            }
            total += best;
        }
        Ok(total / from.len() as f64)
    };
    let forward = direction(&left, &right)?;
    if symmetric {
        Ok((forward + direction(&right, &left)?) / 2.0)
    } else {
        Ok(forward)
    }
}

fn pair_similarities<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    operation: i32,
    n: usize,
) -> Result<Vec<f64>> {
    let targets = targets.iter().map(AsRef::as_ref).collect::<Vec<_>>();
    ffi::pair_numbers(operation, query, &targets, n, "", false)
}

pub fn jaccard_similarities<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    n: usize,
) -> Result<Vec<f64>> {
    pair_similarities(query, targets, PAIR_JACCARD, n)
}

pub fn dice_similarities<S: AsRef<str>>(query: &str, targets: &[S], n: usize) -> Result<Vec<f64>> {
    pair_similarities(query, targets, PAIR_DICE, n)
}

pub fn cosine_similarities<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    n: usize,
) -> Result<Vec<f64>> {
    pair_similarities(query, targets, PAIR_COSINE, n)
}

pub fn overlap_similarities<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    n: usize,
) -> Result<Vec<f64>> {
    pair_similarities(query, targets, PAIR_OVERLAP, n)
}

pub fn ratcliff_obershelp_similarities<S: AsRef<str>>(
    query: &str,
    targets: &[S],
) -> Result<Vec<f64>> {
    pair_similarities(query, targets, PAIR_RATCLIFF_OBERSHELP, 0)
}

macro_rules! plural_ratio {
    ($name:ident, $operation:expr) => {
        pub fn $name<S: AsRef<str>>(query: &str, targets: &[S]) -> Result<Vec<f64>> {
            pair_similarities(query, targets, $operation, 0)
        }
    };
}

plural_ratio!(partial_ratios, PAIR_PARTIAL_RATIO);
plural_ratio!(token_sort_ratios, PAIR_TOKEN_SORT_RATIO);
plural_ratio!(token_set_ratios, PAIR_TOKEN_SET_RATIO);
plural_ratio!(partial_token_sort_ratios, PAIR_PARTIAL_TOKEN_SORT_RATIO);
plural_ratio!(partial_token_set_ratios, PAIR_PARTIAL_TOKEN_SET_RATIO);

pub fn wratios<S: AsRef<str>>(query: &str, targets: &[S]) -> Result<Vec<f64>> {
    let mut values = pair_similarities(query, targets, PAIR_WRATIO, 0)?;
    if query.is_empty() {
        for (value, target) in values.iter_mut().zip(targets) {
            if target.as_ref().is_empty() {
                *value = 1.0;
            }
        }
    }
    Ok(values)
}
