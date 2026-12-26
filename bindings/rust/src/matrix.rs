use crate::alignment::{result_from_raw, AlignmentResult};
use crate::batch::{pair_match, Match, PairMatch, QueryMatches};
use crate::error::{Error, Result};
use crate::ffi::{self, MatrixRef};
use std::collections::HashSet;

/// A row-major signed-int8 substitution matrix over a Unicode alphabet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubstitutionMatrix {
    pub name: String,
    pub alphabet: String,
    pub wildcard_index: usize,
    pub values: Vec<i8>,
    pub gap_score: i64,
    pub gap_open_score: i64,
    pub gap_extend_score: i64,
    pub has_affine_gaps: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MatrixOptions {
    pub wildcard: char,
    pub gap_score: i64,
    pub gap_open_score: i64,
    pub gap_extend_score: i64,
    pub affine_gaps: bool,
}

impl Default for MatrixOptions {
    fn default() -> Self {
        Self {
            wildcard: 'X',
            gap_score: -4,
            gap_open_score: 0,
            gap_extend_score: 0,
            affine_gaps: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MatrixGapOptions {
    pub gap_open_score: i64,
    pub gap_extend_score: i64,
}

impl SubstitutionMatrix {
    pub fn new(
        name: impl Into<String>,
        alphabet: impl Into<String>,
        scores: &[Vec<i32>],
        options: Option<&MatrixOptions>,
    ) -> Result<Self> {
        let name = name.into();
        let alphabet = alphabet.into();
        let symbols = alphabet.chars().collect::<Vec<_>>();
        if symbols.is_empty() || symbols.len() > 256 {
            return Err(Error::new(
                "matrix alphabet must contain 1 through 256 symbols",
            ));
        }
        if symbols.iter().copied().collect::<HashSet<_>>().len() != symbols.len() {
            return Err(Error::new("matrix alphabet contains duplicate symbols"));
        }
        let options = options.copied().unwrap_or_default();
        let wildcard_index = symbols
            .iter()
            .position(|&symbol| symbol == options.wildcard)
            .ok_or_else(|| Error::new("wildcard is absent from matrix alphabet"))?;
        if scores.len() != symbols.len() {
            return Err(Error::new("matrix row count does not match alphabet"));
        }
        let mut values = Vec::with_capacity(symbols.len() * symbols.len());
        for row in scores {
            if row.len() != symbols.len() {
                return Err(Error::new("matrix column count does not match alphabet"));
            }
            for &score in row {
                values.push(i8::try_from(score).map_err(|_| {
                    Error::new(format!("matrix score {score} does not fit in signed int8"))
                })?);
            }
        }
        Ok(Self {
            name,
            alphabet,
            wildcard_index,
            values,
            gap_score: options.gap_score,
            gap_open_score: options.gap_open_score,
            gap_extend_score: options.gap_extend_score,
            has_affine_gaps: options.affine_gaps,
        })
    }

    pub fn stride(&self) -> usize {
        self.alphabet.chars().count()
    }

    fn native(&self) -> MatrixRef<'_> {
        MatrixRef {
            name: &self.name,
            alphabet: &self.alphabet,
            wildcard_index: self.wildcard_index,
            gap_score: self.gap_score,
            gap_open_score: self.gap_open_score,
            gap_extend_score: self.gap_extend_score,
            has_affine: self.has_affine_gaps,
            values: &self.values,
        }
    }

    fn gaps(&self, options: Option<&MatrixGapOptions>) -> (i64, i64) {
        match options {
            Some(options) => (options.gap_open_score, options.gap_extend_score),
            None if self.has_affine_gaps => (self.gap_open_score, self.gap_extend_score),
            None => (self.gap_score, self.gap_score),
        }
    }

    pub fn encode(&self, sequence: &str) -> Result<Vec<u16>> {
        ffi::matrix_encode(self.native(), sequence)
    }

    pub fn score_step_limit(&self, options: Option<&MatrixGapOptions>) -> Result<i64> {
        let (open, extend) = self.gaps(options);
        ffi::matrix_step_limit(self.native(), open, extend)
    }

    pub fn score(
        &self,
        query: &str,
        target: &str,
        options: Option<&MatrixGapOptions>,
    ) -> Result<i64> {
        self.smith_waterman_score(query, target, options)
    }

    pub fn smith_waterman_score(
        &self,
        query: &str,
        target: &str,
        options: Option<&MatrixGapOptions>,
    ) -> Result<i64> {
        let (open, extend) = self.gaps(options);
        ffi::matrix_score(true, self.native(), query, target, open, extend)
    }

    pub fn needleman_wunsch_score(
        &self,
        query: &str,
        target: &str,
        options: Option<&MatrixGapOptions>,
    ) -> Result<i64> {
        let (open, extend) = self.gaps(options);
        ffi::matrix_score(false, self.native(), query, target, open, extend)
    }

    pub fn smith_waterman_path(
        &self,
        query: &str,
        target: &str,
        options: Option<&MatrixGapOptions>,
    ) -> Result<AlignmentResult> {
        let (open, extend) = self.gaps(options);
        Ok(result_from_raw(ffi::matrix_path(
            true,
            self.native(),
            query,
            target,
            open,
            extend,
        )?))
    }

    pub fn needleman_wunsch_path(
        &self,
        query: &str,
        target: &str,
        options: Option<&MatrixGapOptions>,
    ) -> Result<AlignmentResult> {
        let (open, extend) = self.gaps(options);
        Ok(result_from_raw(ffi::matrix_path(
            false,
            self.native(),
            query,
            target,
            open,
            extend,
        )?))
    }

    pub fn smith_waterman_cigar(
        &self,
        query: &str,
        target: &str,
        options: Option<&MatrixGapOptions>,
    ) -> Result<String> {
        Ok(self.smith_waterman_path(query, target, options)?.path.cigar)
    }

    pub fn needleman_wunsch_cigar(
        &self,
        query: &str,
        target: &str,
        options: Option<&MatrixGapOptions>,
    ) -> Result<String> {
        Ok(self
            .needleman_wunsch_path(query, target, options)?
            .path
            .cigar)
    }

    pub fn transpose(&self, name: Option<&str>) -> Result<Self> {
        let size = self.stride();
        if size == 0 || self.values.len() != size * size {
            return Err(Error::new("invalid matrix dimensions"));
        }
        let mut values = vec![0i8; self.values.len()];
        for row in 0..size {
            for column in 0..size {
                values[column * size + row] = self.values[row * size + column];
            }
        }
        Ok(Self {
            name: name
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{}.T", self.name)),
            alphabet: self.alphabet.clone(),
            wildcard_index: self.wildcard_index,
            values,
            gap_score: self.gap_score,
            gap_open_score: self.gap_open_score,
            gap_extend_score: self.gap_extend_score,
            has_affine_gaps: self.has_affine_gaps,
        })
    }

    pub fn cdist<Q: AsRef<str>, T: AsRef<str>>(
        &self,
        queries: &[Q],
        targets: &[T],
        local: bool,
        options: Option<&MatrixGapOptions>,
    ) -> Result<Vec<Vec<f64>>> {
        let (open, extend) = self.gaps(options);
        let queries = queries.iter().map(AsRef::as_ref).collect::<Vec<_>>();
        let targets = targets.iter().map(AsRef::as_ref).collect::<Vec<_>>();
        ffi::matrix_cdist(local, self.native(), &queries, &targets, open, extend)
    }

    pub fn cdist_above_threshold<Q: AsRef<str>, T: AsRef<str>>(
        &self,
        queries: &[Q],
        targets: &[T],
        local: bool,
        threshold: f64,
        options: Option<&MatrixGapOptions>,
    ) -> Result<Vec<PairMatch>> {
        if !threshold.is_finite() {
            return Err(Error::new("threshold must be finite"));
        }
        self.select(
            queries,
            targets,
            local,
            options,
            ffi::MatrixSelection::Threshold(threshold),
        )?
        .into_iter()
        .map(|value| pair_match(queries, targets, value))
        .collect()
    }

    pub fn cdist_top_k<Q: AsRef<str>, T: AsRef<str>>(
        &self,
        queries: &[Q],
        targets: &[T],
        local: bool,
        k: usize,
        options: Option<&MatrixGapOptions>,
    ) -> Result<Vec<PairMatch>> {
        self.select(
            queries,
            targets,
            local,
            options,
            ffi::MatrixSelection::TopK(k),
        )?
        .into_iter()
        .map(|value| pair_match(queries, targets, value))
        .collect()
    }

    pub fn cdist_top_k_per_query<Q: AsRef<str>, T: AsRef<str>>(
        &self,
        queries: &[Q],
        targets: &[T],
        local: bool,
        k: usize,
        options: Option<&MatrixGapOptions>,
    ) -> Result<Vec<QueryMatches>> {
        let selected = self.select(
            queries,
            targets,
            local,
            options,
            ffi::MatrixSelection::PerQuery(k),
        )?;
        let mut groups: Vec<QueryMatches> = queries
            .iter()
            .enumerate()
            .map(|(index, query)| QueryMatches {
                query: query.as_ref().to_owned(),
                index,
                matches: Vec::new(),
            })
            .collect();
        for value in selected {
            let group = groups
                .get_mut(value.query_index)
                .ok_or_else(|| Error::new("native query index is out of range"))?;
            let target = targets
                .get(value.target_index)
                .ok_or_else(|| Error::new("native target index is out of range"))?;
            group.matches.push(Match {
                target: target.as_ref().to_owned(),
                score: value.score,
                index: value.target_index,
            });
        }
        Ok(groups)
    }

    fn select<Q: AsRef<str>, T: AsRef<str>>(
        &self,
        queries: &[Q],
        targets: &[T],
        local: bool,
        options: Option<&MatrixGapOptions>,
        selection: ffi::MatrixSelection,
    ) -> Result<Vec<ffi::RawPairMatch>> {
        let queries = queries.iter().map(AsRef::as_ref).collect::<Vec<_>>();
        let targets = targets.iter().map(AsRef::as_ref).collect::<Vec<_>>();
        ffi::matrix_select(
            local,
            self.native(),
            &queries,
            &targets,
            self.gaps(options),
            selection,
        )
    }
}

pub fn available_matrices() -> Result<Vec<String>> {
    ffi::matrix_available()
}

pub fn builtin_matrix(name: &str) -> Result<SubstitutionMatrix> {
    let raw = ffi::matrix_get(name)?;
    Ok(SubstitutionMatrix {
        name: raw.name,
        alphabet: raw.alphabet,
        wildcard_index: raw.wildcard_index,
        values: raw.values,
        gap_score: raw.gap_score,
        gap_open_score: raw.gap_open_score,
        gap_extend_score: raw.gap_extend_score,
        has_affine_gaps: raw.has_affine,
    })
}

pub fn substitution_matrix_encode(matrix: &SubstitutionMatrix, sequence: &str) -> Result<Vec<u16>> {
    matrix.encode(sequence)
}

pub fn substitution_matrix_score(
    matrix: &SubstitutionMatrix,
    query: &str,
    target: &str,
) -> Result<i64> {
    matrix.score(query, target, None)
}

pub fn substitution_matrix_score_step_limit(matrix: &SubstitutionMatrix) -> Result<i64> {
    matrix.score_step_limit(None)
}

pub fn substitution_matrix_transpose(
    matrix: &SubstitutionMatrix,
    name: Option<&str>,
) -> Result<SubstitutionMatrix> {
    matrix.transpose(name)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NcbiMatrixOptions {
    pub name: String,
    pub wildcard: char,
    pub matrix: MatrixOptions,
}

impl Default for NcbiMatrixOptions {
    fn default() -> Self {
        Self {
            name: "<unnamed>".to_owned(),
            wildcard: 'X',
            matrix: MatrixOptions::default(),
        }
    }
}

pub fn substitution_matrix_from_ncbi_text(
    text: &str,
    options: Option<&NcbiMatrixOptions>,
) -> Result<SubstitutionMatrix> {
    let options = options.cloned().unwrap_or_default();
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split_whitespace().collect::<Vec<_>>());
    let header = lines
        .next()
        .ok_or_else(|| Error::new("NCBI matrix has no header"))?;
    if header.is_empty() {
        return Err(Error::new("NCBI matrix has an empty header"));
    }
    let rows = lines.collect::<Vec<_>>();
    if rows.len() != header.len() {
        return Err(Error::new("NCBI matrix row count does not match header"));
    }
    let mut scores = Vec::with_capacity(rows.len());
    for (index, row) in rows.into_iter().enumerate() {
        if row.len() != header.len() + 1 || row[0] != header[index] {
            return Err(Error::new(format!(
                "NCBI matrix row {} does not match header",
                index + 1
            )));
        }
        scores.push(
            row[1..]
                .iter()
                .map(|value| {
                    value
                        .parse::<i32>()
                        .map_err(|_| Error::new(format!("non-integer NCBI matrix score {value:?}")))
                })
                .collect::<Result<Vec<_>>>()?,
        );
    }
    let mut matrix_options = options.matrix;
    matrix_options.wildcard = options.wildcard;
    SubstitutionMatrix::new(
        options.name,
        header.join(""),
        &scores,
        Some(&matrix_options),
    )
}

pub fn identity_matrix(
    name: &str,
    alphabet: &str,
    match_score: i32,
    mismatch_score: i32,
    wildcard: char,
    options: Option<&MatrixOptions>,
) -> Result<SubstitutionMatrix> {
    let mut symbols = alphabet.chars().collect::<Vec<_>>();
    if !symbols.contains(&wildcard) {
        symbols.push(wildcard);
    }
    let wildcard_index = symbols
        .iter()
        .position(|&symbol| symbol == wildcard)
        .unwrap();
    let mut scores = vec![vec![mismatch_score; symbols.len()]; symbols.len()];
    for (index, row) in scores.iter_mut().enumerate() {
        row[index] = match_score;
    }
    scores[wildcard_index].fill(mismatch_score);
    for row in &mut scores {
        row[wildcard_index] = mismatch_score;
    }
    let mut options = options.copied().unwrap_or(MatrixOptions {
        gap_score: -1,
        ..MatrixOptions::default()
    });
    options.wildcard = wildcard;
    SubstitutionMatrix::new(
        name,
        symbols.into_iter().collect::<String>(),
        &scores,
        Some(&options),
    )
}

pub fn ascii_matrix(
    name: &str,
    match_score: i32,
    mismatch_score: i32,
    options: Option<&MatrixOptions>,
) -> Result<SubstitutionMatrix> {
    let alphabet = (0u8..=127).map(char::from).collect::<String>();
    identity_matrix(
        name,
        &alphabet,
        match_score,
        mismatch_score,
        char::from(127),
        options,
    )
}

macro_rules! builtin {
    ($function:ident, $name:literal) => {
        pub fn $function() -> Result<SubstitutionMatrix> {
            builtin_matrix($name)
        }
    };
}

builtin!(blosum30, "BLOSUM30");
builtin!(blosum35, "BLOSUM35");
builtin!(blosum40, "BLOSUM40");
builtin!(blosum45, "BLOSUM45");
builtin!(blosum50, "BLOSUM50");
builtin!(blosum55, "BLOSUM55");
builtin!(blosum60, "BLOSUM60");
builtin!(blosum62, "BLOSUM62");
builtin!(blosum65, "BLOSUM65");
builtin!(blosum70, "BLOSUM70");
builtin!(blosum75, "BLOSUM75");
builtin!(blosum80, "BLOSUM80");
builtin!(blosum85, "BLOSUM85");
builtin!(blosum90, "BLOSUM90");
builtin!(blosum100, "BLOSUM100");

builtin!(pam10, "PAM10");
builtin!(pam20, "PAM20");
builtin!(pam30, "PAM30");
builtin!(pam40, "PAM40");
builtin!(pam50, "PAM50");
builtin!(pam60, "PAM60");
builtin!(pam70, "PAM70");
builtin!(pam80, "PAM80");
builtin!(pam90, "PAM90");
builtin!(pam100, "PAM100");
builtin!(pam110, "PAM110");
builtin!(pam120, "PAM120");
builtin!(pam130, "PAM130");
builtin!(pam140, "PAM140");
builtin!(pam150, "PAM150");
builtin!(pam160, "PAM160");
builtin!(pam170, "PAM170");
builtin!(pam180, "PAM180");
builtin!(pam190, "PAM190");
builtin!(pam200, "PAM200");
builtin!(pam210, "PAM210");
builtin!(pam220, "PAM220");
builtin!(pam230, "PAM230");
builtin!(pam240, "PAM240");
builtin!(pam250, "PAM250");
builtin!(pam260, "PAM260");
builtin!(pam270, "PAM270");
builtin!(pam280, "PAM280");
builtin!(pam290, "PAM290");
builtin!(pam300, "PAM300");
builtin!(pam310, "PAM310");
builtin!(pam320, "PAM320");
builtin!(pam330, "PAM330");
builtin!(pam340, "PAM340");
builtin!(pam350, "PAM350");
builtin!(pam360, "PAM360");
builtin!(pam370, "PAM370");
builtin!(pam380, "PAM380");
builtin!(pam390, "PAM390");
builtin!(pam400, "PAM400");
builtin!(pam410, "PAM410");
builtin!(pam420, "PAM420");
builtin!(pam430, "PAM430");
builtin!(pam440, "PAM440");
builtin!(pam450, "PAM450");
builtin!(pam460, "PAM460");
builtin!(pam470, "PAM470");
builtin!(pam480, "PAM480");
builtin!(pam490, "PAM490");
builtin!(pam500, "PAM500");
builtin!(nuc44, "NUC.4.4");
builtin!(dna_match, "DNA_MATCH");
builtin!(ascii_text, "ASCII");
