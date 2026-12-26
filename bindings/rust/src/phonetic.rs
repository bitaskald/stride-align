use crate::error::{Error, Result};
use crate::ffi;

const UNARY_SOUNDEX: i32 = 0;
const UNARY_METAPHONE: i32 = 1;
const UNARY_NYSIIS: i32 = 2;
const UNARY_MATCH_RATING_CODEX: i32 = 3;
const UNARY_CAVERPHONE: i32 = 4;
const UNARY_COLOGNE_PHONETIC: i32 = 5;
const UNARY_DAITCH_MOKOTOFF: i32 = 6;
const UNARY_BEIDER_MORSE: i32 = 7;

const PAIR_SOUNDEX_EQUAL: i32 = 0;
const PAIR_METAPHONE_EQUAL: i32 = 1;
const PAIR_NYSIIS_EQUAL: i32 = 2;
const PAIR_MATCH_RATING_COMPARE: i32 = 3;

#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum MetaphoneVariant {
    #[default]
    Philips = 0,
    Jellyfish = 1,
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum DoubleMetaphoneVariant {
    #[default]
    Commons = 0,
    Python = 1,
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum BmpmRuleType {
    #[default]
    Approx = 0,
    Exact = 1,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DoubleMetaphoneResult {
    pub primary: String,
    pub alternate: String,
}

pub fn soundex(input: &str) -> Result<String> {
    ffi::unary_string(UNARY_SOUNDEX, input, 0, 0, false, false)
}

pub fn soundex_equal(query: &str, target: &str) -> Result<bool> {
    ffi::pair_bool(PAIR_SOUNDEX_EQUAL, query, target, 0)
}

pub fn metaphone(input: &str, variant: MetaphoneVariant) -> Result<String> {
    ffi::unary_string(UNARY_METAPHONE, input, variant as i64, 0, false, false)
}

pub fn metaphone_equal(query: &str, target: &str, variant: MetaphoneVariant) -> Result<bool> {
    ffi::pair_bool(PAIR_METAPHONE_EQUAL, query, target, variant as i32)
}

pub fn nysiis(input: &str) -> Result<String> {
    ffi::unary_string(UNARY_NYSIIS, input, 0, 0, false, false)
}

pub fn nysiis_equal(query: &str, target: &str) -> Result<bool> {
    ffi::pair_bool(PAIR_NYSIIS_EQUAL, query, target, 0)
}

pub fn match_rating_codex(input: &str) -> Result<String> {
    ffi::unary_string(UNARY_MATCH_RATING_CODEX, input, 0, 0, false, false)
}

pub fn match_rating_compare(query: &str, target: &str) -> Result<bool> {
    ffi::pair_bool(PAIR_MATCH_RATING_COMPARE, query, target, 0)
}

pub fn caverphone(input: &str) -> Result<String> {
    ffi::unary_string(UNARY_CAVERPHONE, input, 0, 0, false, false)
}

pub fn cologne_phonetic(input: &str) -> Result<String> {
    ffi::unary_string(UNARY_COLOGNE_PHONETIC, input, 0, 0, false, false)
}

pub fn daitch_mokotoff(input: &str, branching: bool, folding: bool) -> Result<String> {
    ffi::unary_string(UNARY_DAITCH_MOKOTOFF, input, 0, 0, branching, folding)
}

pub fn double_metaphone(
    input: &str,
    maximum_length: usize,
    variant: DoubleMetaphoneVariant,
) -> Result<DoubleMetaphoneResult> {
    let (primary, alternate) = ffi::double_metaphone(input, maximum_length, variant as i32)?;
    Ok(DoubleMetaphoneResult { primary, alternate })
}

pub fn double_metaphones<S: AsRef<str>>(
    inputs: &[S],
    maximum_length: usize,
    variant: DoubleMetaphoneVariant,
) -> Result<Vec<DoubleMetaphoneResult>> {
    let inputs = inputs.iter().map(AsRef::as_ref).collect::<Vec<_>>();
    Ok(
        ffi::double_metaphones(&inputs, maximum_length, variant as i32)?
            .into_iter()
            .map(|(primary, alternate)| DoubleMetaphoneResult { primary, alternate })
            .collect(),
    )
}

pub fn beider_morse(
    input: &str,
    rule_type: BmpmRuleType,
    concat: bool,
    max_phonemes: usize,
) -> Result<String> {
    let max_phonemes =
        i64::try_from(max_phonemes).map_err(|_| Error::new("max_phonemes does not fit in i64"))?;
    ffi::unary_string(
        UNARY_BEIDER_MORSE,
        input,
        rule_type as i64,
        max_phonemes,
        concat,
        false,
    )
}

fn unary_all<S: AsRef<str>>(
    inputs: &[S],
    operation: i32,
    option_a: i64,
    option_b: i64,
    bool_a: bool,
    bool_b: bool,
) -> Result<Vec<String>> {
    let inputs = inputs.iter().map(AsRef::as_ref).collect::<Vec<_>>();
    ffi::unary_strings(operation, &inputs, option_a, option_b, bool_a, bool_b)
}

pub fn soundex_all<S: AsRef<str>>(inputs: &[S]) -> Result<Vec<String>> {
    unary_all(inputs, UNARY_SOUNDEX, 0, 0, false, false)
}

pub fn metaphone_all<S: AsRef<str>>(
    inputs: &[S],
    variant: MetaphoneVariant,
) -> Result<Vec<String>> {
    unary_all(inputs, UNARY_METAPHONE, variant as i64, 0, false, false)
}

pub fn nysiis_all<S: AsRef<str>>(inputs: &[S]) -> Result<Vec<String>> {
    unary_all(inputs, UNARY_NYSIIS, 0, 0, false, false)
}

pub fn match_rating_codex_all<S: AsRef<str>>(inputs: &[S]) -> Result<Vec<String>> {
    unary_all(inputs, UNARY_MATCH_RATING_CODEX, 0, 0, false, false)
}

pub fn caverphone_all<S: AsRef<str>>(inputs: &[S]) -> Result<Vec<String>> {
    unary_all(inputs, UNARY_CAVERPHONE, 0, 0, false, false)
}

pub fn cologne_phonetic_all<S: AsRef<str>>(inputs: &[S]) -> Result<Vec<String>> {
    unary_all(inputs, UNARY_COLOGNE_PHONETIC, 0, 0, false, false)
}

pub fn daitch_mokotoff_all<S: AsRef<str>>(
    inputs: &[S],
    branching: bool,
    folding: bool,
) -> Result<Vec<String>> {
    unary_all(inputs, UNARY_DAITCH_MOKOTOFF, 0, 0, branching, folding)
}

pub fn beider_morse_all<S: AsRef<str>>(
    inputs: &[S],
    rule_type: BmpmRuleType,
    concat: bool,
    max_phonemes: usize,
) -> Result<Vec<String>> {
    let max_phonemes =
        i64::try_from(max_phonemes).map_err(|_| Error::new("max_phonemes does not fit in i64"))?;
    unary_all(
        inputs,
        UNARY_BEIDER_MORSE,
        rule_type as i64,
        max_phonemes,
        concat,
        false,
    )
}

fn pair_all<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    operation: i32,
    variant: i32,
) -> Result<Vec<bool>> {
    let targets = targets.iter().map(AsRef::as_ref).collect::<Vec<_>>();
    ffi::pair_bools(operation, query, &targets, variant)
}

pub fn soundex_equals<S: AsRef<str>>(query: &str, targets: &[S]) -> Result<Vec<bool>> {
    pair_all(query, targets, PAIR_SOUNDEX_EQUAL, 0)
}

pub fn metaphone_equals<S: AsRef<str>>(
    query: &str,
    targets: &[S],
    variant: MetaphoneVariant,
) -> Result<Vec<bool>> {
    pair_all(query, targets, PAIR_METAPHONE_EQUAL, variant as i32)
}

pub fn nysiis_equals<S: AsRef<str>>(query: &str, targets: &[S]) -> Result<Vec<bool>> {
    pair_all(query, targets, PAIR_NYSIIS_EQUAL, 0)
}

pub fn match_rating_compares<S: AsRef<str>>(query: &str, targets: &[S]) -> Result<Vec<bool>> {
    pair_all(query, targets, PAIR_MATCH_RATING_COMPARE, 0)
}
