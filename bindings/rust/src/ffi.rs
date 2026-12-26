use crate::backend::BackendKind;
use crate::error::{Error, Result};
use libloading::Library;
use std::ffi::{c_char, c_double, c_int, c_void, CStr};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::ptr;
use std::slice;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

pub(crate) struct EmbeddedBackend {
    pub(crate) name: &'static str,
    pub(crate) bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/embedded_backends.rs"));

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiString {
    data: *const c_char,
    size: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiStrings {
    data: *const c_char,
    data_size: usize,
    offsets: *const usize,
    count: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiBytes {
    data: *mut c_char,
    size: usize,
}

impl FfiBytes {
    const EMPTY: Self = Self {
        data: ptr::null_mut(),
        size: 0,
    };
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiDoubles {
    data: *mut c_double,
    size: usize,
}

impl FfiDoubles {
    const EMPTY: Self = Self {
        data: ptr::null_mut(),
        size: 0,
    };
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiDoubleSequences {
    data: *const c_double,
    data_size: usize,
    offsets: *const usize,
    count: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiUints {
    data: *mut u64,
    size: usize,
}

impl FfiUints {
    const EMPTY: Self = Self {
        data: ptr::null_mut(),
        size: 0,
    };
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiRankedMatch {
    score: c_double,
    index: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiRankedMatches {
    data: *mut FfiRankedMatch,
    size: usize,
}

impl FfiRankedMatches {
    const EMPTY: Self = Self {
        data: ptr::null_mut(),
        size: 0,
    };
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiMatrixMatch {
    score: c_double,
    query_index: usize,
    target_index: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiMatrixMatches {
    data: *mut FfiMatrixMatch,
    size: usize,
}

impl FfiMatrixMatches {
    const EMPTY: Self = Self {
        data: ptr::null_mut(),
        size: 0,
    };
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiGroupedMatches {
    data: *mut FfiRankedMatch,
    data_size: usize,
    offsets: *mut usize,
    query_count: usize,
}

impl FfiGroupedMatches {
    const EMPTY: Self = Self {
        data: ptr::null_mut(),
        data_size: 0,
        offsets: ptr::null_mut(),
        query_count: 0,
    };
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiStringList {
    data: *mut c_char,
    data_size: usize,
    offsets: *mut usize,
    count: usize,
}

impl FfiStringList {
    const EMPTY: Self = Self {
        data: ptr::null_mut(),
        data_size: 0,
        offsets: ptr::null_mut(),
        count: 0,
    };
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct NativeScoreOptions {
    pub(crate) match_score: i64,
    pub(crate) mismatch_score: i64,
    pub(crate) gap_open_score: i64,
    pub(crate) gap_extend_score: i64,
    pub(crate) prefix_weight: f64,
    pub(crate) prefix_threshold: f64,
    pub(crate) prefix_cap: usize,
}

impl Default for NativeScoreOptions {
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

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiAlignmentPath {
    score: i64,
    query_start: usize,
    query_end: usize,
    target_start: usize,
    target_end: usize,
    operations: FfiBytes,
    cigar: FfiBytes,
    matches: usize,
    mismatches: usize,
    insertions: usize,
    deletions: usize,
    aligned_length: usize,
    aligned_query: FfiBytes,
    aligned_target: FfiBytes,
}

impl FfiAlignmentPath {
    const EMPTY: Self = Self {
        score: 0,
        query_start: 0,
        query_end: 0,
        target_start: 0,
        target_end: 0,
        operations: FfiBytes::EMPTY,
        cigar: FfiBytes::EMPTY,
        matches: 0,
        mismatches: 0,
        insertions: 0,
        deletions: 0,
        aligned_length: 0,
        aligned_query: FfiBytes::EMPTY,
        aligned_target: FfiBytes::EMPTY,
    };
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiMatrixView {
    name: FfiString,
    alphabet: FfiString,
    wildcard_index: usize,
    gap_score: i64,
    gap_open_score: i64,
    gap_extend_score: i64,
    has_affine: c_int,
    values: *const i8,
    values_size: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfiMatrixData {
    name: FfiBytes,
    alphabet: FfiBytes,
    wildcard_index: usize,
    gap_score: i64,
    gap_open_score: i64,
    gap_extend_score: i64,
    has_affine: c_int,
    values: *mut i8,
    values_size: usize,
}

impl FfiMatrixData {
    const EMPTY: Self = Self {
        name: FfiBytes::EMPTY,
        alphabet: FfiBytes::EMPTY,
        wildcard_index: 0,
        gap_score: 0,
        gap_open_score: 0,
        gap_extend_score: 0,
        has_affine: 0,
        values: ptr::null_mut(),
        values_size: 0,
    };
}

type FreeFn = unsafe extern "C" fn(*mut c_void);
type FreePathFn = unsafe extern "C" fn(*mut FfiAlignmentPath);
type FreeMatrixFn = unsafe extern "C" fn(*mut FfiMatrixData);
type ScoreCutoffFn = unsafe extern "C" fn(
    c_int,
    FfiString,
    FfiString,
    i64,
    f64,
    *mut c_double,
    *mut FfiBytes,
) -> c_int;
type ScoresCutoffFn = unsafe extern "C" fn(
    c_int,
    FfiString,
    FfiStrings,
    i64,
    f64,
    *mut FfiDoubles,
    *mut FfiBytes,
) -> c_int;
type MatrixSelectFn = unsafe extern "C" fn(
    c_int,
    FfiMatrixView,
    FfiStrings,
    FfiStrings,
    i64,
    i64,
    c_int,
    usize,
    f64,
    *mut FfiMatrixMatches,
    *mut FfiBytes,
) -> c_int;
type ScoreFn = unsafe extern "C" fn(
    c_int,
    FfiString,
    FfiString,
    NativeScoreOptions,
    *mut c_double,
    *mut FfiBytes,
) -> c_int;
type ScoresFn = unsafe extern "C" fn(
    c_int,
    FfiString,
    FfiStrings,
    NativeScoreOptions,
    *mut FfiDoubles,
    *mut FfiBytes,
) -> c_int;
type TopKFn = unsafe extern "C" fn(
    c_int,
    FfiString,
    FfiStrings,
    usize,
    NativeScoreOptions,
    c_int,
    *mut FfiRankedMatches,
    *mut FfiBytes,
) -> c_int;
type CDistFn = unsafe extern "C" fn(
    c_int,
    FfiStrings,
    FfiStrings,
    NativeScoreOptions,
    *mut FfiDoubles,
    *mut FfiBytes,
) -> c_int;
type CDistThresholdFn = unsafe extern "C" fn(
    c_int,
    FfiStrings,
    FfiStrings,
    c_double,
    NativeScoreOptions,
    *mut FfiMatrixMatches,
    *mut FfiBytes,
) -> c_int;
type CDistTopKFn = unsafe extern "C" fn(
    c_int,
    FfiStrings,
    FfiStrings,
    usize,
    c_int,
    NativeScoreOptions,
    *mut FfiMatrixMatches,
    *mut FfiBytes,
) -> c_int;
type CDistPerQueryFn = unsafe extern "C" fn(
    c_int,
    FfiStrings,
    FfiStrings,
    usize,
    NativeScoreOptions,
    *mut FfiGroupedMatches,
    *mut FfiBytes,
) -> c_int;
type PairNumberFn = unsafe extern "C" fn(
    c_int,
    FfiString,
    FfiString,
    usize,
    FfiString,
    c_int,
    *mut c_double,
    *mut FfiBytes,
) -> c_int;
type PairNumbersFn = unsafe extern "C" fn(
    c_int,
    FfiString,
    FfiStrings,
    usize,
    FfiString,
    c_int,
    *mut FfiDoubles,
    *mut FfiBytes,
) -> c_int;
type LcsSubstringFn =
    unsafe extern "C" fn(FfiString, FfiString, *mut FfiBytes, *mut FfiBytes) -> c_int;
type LcsSubstringsFn =
    unsafe extern "C" fn(FfiString, FfiStrings, *mut FfiStringList, *mut FfiBytes) -> c_int;
type PairBoolFn =
    unsafe extern "C" fn(c_int, FfiString, FfiString, c_int, *mut c_int, *mut FfiBytes) -> c_int;
type PairBoolsFn = unsafe extern "C" fn(
    c_int,
    FfiString,
    FfiStrings,
    c_int,
    *mut FfiUints,
    *mut FfiBytes,
) -> c_int;
type UnaryStringFn = unsafe extern "C" fn(
    c_int,
    FfiString,
    i64,
    i64,
    c_int,
    c_int,
    *mut FfiBytes,
    *mut FfiBytes,
) -> c_int;
type UnaryStringsFn = unsafe extern "C" fn(
    c_int,
    FfiStrings,
    i64,
    i64,
    c_int,
    c_int,
    *mut FfiStringList,
    *mut FfiBytes,
) -> c_int;
type DoubleMetaphoneFn = unsafe extern "C" fn(
    FfiString,
    usize,
    c_int,
    *mut FfiBytes,
    *mut FfiBytes,
    *mut FfiBytes,
) -> c_int;
type DoubleMetaphonesFn = unsafe extern "C" fn(
    FfiStrings,
    usize,
    c_int,
    *mut FfiStringList,
    *mut FfiStringList,
    *mut FfiBytes,
) -> c_int;
type DtwFn = unsafe extern "C" fn(
    *const c_double,
    usize,
    *const c_double,
    usize,
    c_double,
    c_int,
    c_double,
    *mut c_double,
    *mut FfiBytes,
) -> c_int;
type DtwDistancesFn = unsafe extern "C" fn(
    *const c_double,
    usize,
    FfiDoubleSequences,
    c_double,
    c_int,
    c_double,
    *mut FfiDoubles,
    *mut FfiBytes,
) -> c_int;
type AlignmentPathFn = unsafe extern "C" fn(
    c_int,
    FfiString,
    FfiString,
    NativeScoreOptions,
    *mut FfiAlignmentPath,
    *mut FfiBytes,
) -> c_int;
type MatrixAvailableFn = unsafe extern "C" fn(*mut FfiStringList, *mut FfiBytes) -> c_int;
type MatrixGetFn = unsafe extern "C" fn(FfiString, *mut FfiMatrixData, *mut FfiBytes) -> c_int;
type MatrixStepLimitFn =
    unsafe extern "C" fn(FfiMatrixView, i64, i64, *mut i64, *mut FfiBytes) -> c_int;
type MatrixEncodeFn =
    unsafe extern "C" fn(FfiMatrixView, FfiString, *mut FfiUints, *mut FfiBytes) -> c_int;
type MatrixScoreFn = unsafe extern "C" fn(
    c_int,
    FfiMatrixView,
    FfiString,
    FfiString,
    i64,
    i64,
    *mut i64,
    *mut FfiBytes,
) -> c_int;
type MatrixCDistFn = unsafe extern "C" fn(
    c_int,
    FfiMatrixView,
    FfiStrings,
    FfiStrings,
    i64,
    i64,
    *mut FfiDoubles,
    *mut FfiBytes,
) -> c_int;
type MatrixPathFn = unsafe extern "C" fn(
    c_int,
    FfiMatrixView,
    FfiString,
    FfiString,
    i64,
    i64,
    *mut FfiAlignmentPath,
    *mut FfiBytes,
) -> c_int;

struct Api {
    free: FreeFn,
    free_path: FreePathFn,
    free_matrix: FreeMatrixFn,
    score: ScoreFn,
    scores: ScoresFn,
    score_cutoff: ScoreCutoffFn,
    scores_cutoff: ScoresCutoffFn,
    matrix_select: MatrixSelectFn,
    top_k: TopKFn,
    cdist: CDistFn,
    cdist_above_threshold: CDistThresholdFn,
    cdist_top_k: CDistTopKFn,
    cdist_top_k_per_query: CDistPerQueryFn,
    pair_number: PairNumberFn,
    pair_numbers: PairNumbersFn,
    lcs_substring: LcsSubstringFn,
    lcs_substrings: LcsSubstringsFn,
    pair_bool: PairBoolFn,
    pair_bools: PairBoolsFn,
    unary_string: UnaryStringFn,
    unary_strings: UnaryStringsFn,
    double_metaphone: DoubleMetaphoneFn,
    double_metaphones: DoubleMetaphonesFn,
    dtw: DtwFn,
    dtw_distances: DtwDistancesFn,
    alignment_path: AlignmentPathFn,
    matrix_available: MatrixAvailableFn,
    matrix_get: MatrixGetFn,
    matrix_step_limit: MatrixStepLimitFn,
    matrix_encode: MatrixEncodeFn,
    matrix_score: MatrixScoreFn,
    matrix_cdist: MatrixCDistFn,
    matrix_path: MatrixPathFn,
}

impl Api {
    unsafe fn load(library: &Library) -> Result<Self> {
        macro_rules! symbol {
            ($name:literal, $kind:ty) => {
                *library
                    .get::<$kind>(concat!($name, "\0").as_bytes())
                    .map_err(|error| {
                        Error::new(format!("missing native symbol {}: {error}", $name))
                    })?
            };
        }
        Ok(Self {
            free: symbol!("stride_go_free", FreeFn),
            free_path: symbol!("stride_go_free_path", FreePathFn),
            free_matrix: symbol!("stride_go_free_matrix", FreeMatrixFn),
            score: symbol!("stride_go_score", ScoreFn),
            scores: symbol!("stride_go_scores", ScoresFn),
            score_cutoff: symbol!("stride_go_score_cutoff", ScoreCutoffFn),
            scores_cutoff: symbol!("stride_go_scores_cutoff", ScoresCutoffFn),
            matrix_select: symbol!("stride_go_matrix_select", MatrixSelectFn),
            top_k: symbol!("stride_go_top_k", TopKFn),
            cdist: symbol!("stride_go_cdist", CDistFn),
            cdist_above_threshold: symbol!("stride_go_cdist_above_threshold", CDistThresholdFn),
            cdist_top_k: symbol!("stride_go_cdist_top_k", CDistTopKFn),
            cdist_top_k_per_query: symbol!("stride_go_cdist_top_k_per_query", CDistPerQueryFn),
            pair_number: symbol!("stride_go_pair_number", PairNumberFn),
            pair_numbers: symbol!("stride_go_pair_numbers", PairNumbersFn),
            lcs_substring: symbol!("stride_go_lcs_substring", LcsSubstringFn),
            lcs_substrings: symbol!("stride_go_lcs_substrings", LcsSubstringsFn),
            pair_bool: symbol!("stride_go_pair_bool", PairBoolFn),
            pair_bools: symbol!("stride_go_pair_bools", PairBoolsFn),
            unary_string: symbol!("stride_go_unary_string", UnaryStringFn),
            unary_strings: symbol!("stride_go_unary_strings", UnaryStringsFn),
            double_metaphone: symbol!("stride_go_double_metaphone", DoubleMetaphoneFn),
            double_metaphones: symbol!("stride_go_double_metaphones", DoubleMetaphonesFn),
            dtw: symbol!("stride_go_dtw", DtwFn),
            dtw_distances: symbol!("stride_go_dtw_distances", DtwDistancesFn),
            alignment_path: symbol!("stride_go_alignment_path", AlignmentPathFn),
            matrix_available: symbol!("stride_go_matrix_available", MatrixAvailableFn),
            matrix_get: symbol!("stride_go_matrix_get", MatrixGetFn),
            matrix_step_limit: symbol!("stride_go_matrix_score_step_limit", MatrixStepLimitFn),
            matrix_encode: symbol!("stride_go_matrix_encode", MatrixEncodeFn),
            matrix_score: symbol!("stride_go_matrix_score", MatrixScoreFn),
            matrix_cdist: symbol!("stride_go_matrix_cdist", MatrixCDistFn),
            matrix_path: symbol!("stride_go_matrix_path", MatrixPathFn),
        })
    }
}

struct ExtractedLibrary {
    directory: PathBuf,
}

impl Drop for ExtractedLibrary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

struct Native {
    api: Api,
    _library: Library,
    backend: BackendKind,
}

struct State {
    native: Native,
    compatible: Vec<BackendKind>,
}

enum Initialization {
    Ready(Box<State>),
    Failed(Error),
}

static INITIALIZATION: OnceLock<Initialization> = OnceLock::new();
static EXTRACTION_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn state() -> Result<&'static State> {
    match INITIALIZATION.get_or_init(|| match initialize() {
        Ok(state) => Initialization::Ready(Box::new(state)),
        Err(error) => Initialization::Failed(error),
    }) {
        Initialization::Ready(state) => Ok(state.as_ref()),
        Initialization::Failed(error) => Err(error.clone()),
    }
}

fn native() -> Result<&'static Native> {
    Ok(&state()?.native)
}

pub(crate) fn active_backend() -> Result<BackendKind> {
    Ok(native()?.backend)
}

pub(crate) fn compatible_backends() -> Result<Vec<BackendKind>> {
    Ok(state()?.compatible.clone())
}

fn initialize() -> Result<State> {
    let generic_blob = embedded("generic")
        .ok_or_else(|| Error::new("the portable native backend was not packaged"))?;
    let generic = load_backend(generic_blob)?;
    let candidates = detector_candidates(&generic)?;
    let compatible = candidates
        .iter()
        .map(|name| {
            BackendKind::parse(name).ok_or_else(|| {
                Error::new(format!("native detector returned unknown backend {name:?}"))
            })
        })
        .collect::<Result<Vec<_>>>()?;

    if let Some(requested) = std::env::var_os("STRIDE_ALIGN_RUST_BACKEND") {
        let requested = requested
            .into_string()
            .map_err(|_| Error::new("STRIDE_ALIGN_RUST_BACKEND is not valid Unicode"))?;
        if !candidates.iter().any(|candidate| candidate == &requested) {
            return Err(Error::new(format!(
                "requested backend {requested:?} is not packaged and CPU-compatible; available: {}",
                candidates.join(", ")
            )));
        }
        let kind = BackendKind::parse(&requested).unwrap();
        let selected = if requested == "generic" {
            Native {
                backend: kind,
                ..generic
            }
        } else {
            load_backend(
                embedded(&requested)
                    .ok_or_else(|| Error::new(format!("backend {requested:?} is missing")))?,
            )?
        };
        return Ok(State {
            native: Native {
                backend: kind,
                ..selected
            },
            compatible,
        });
    }

    let mut generic = Some(generic);
    for candidate in &candidates {
        let kind = BackendKind::parse(candidate).unwrap();
        if candidate == "generic" {
            return Ok(State {
                native: Native {
                    backend: kind,
                    ..generic.take().unwrap()
                },
                compatible,
            });
        }
        if let Some(blob) = embedded(candidate) {
            if let Ok(selected) = load_backend(blob) {
                return Ok(State {
                    native: Native {
                        backend: kind,
                        ..selected
                    },
                    compatible,
                });
            }
        }
    }
    Err(Error::new(
        "the generic backend was absent from the detector result",
    ))
}

fn embedded(name: &str) -> Option<&'static EmbeddedBackend> {
    EMBEDDED_BACKENDS
        .iter()
        .find(|backend| backend.name == name)
}

fn load_backend(backend: &EmbeddedBackend) -> Result<Native> {
    let (path, extracted) = extract(backend)?;
    let library = unsafe { Library::new(&path) }.map_err(|error| {
        Error::new(format!(
            "could not load backend {:?}: {error}",
            backend.name
        ))
    })?;
    let api = unsafe { Api::load(&library) }?;
    // Unix keeps the mapped inode alive after unlink. Remove the private
    // extraction directory now because process-global OnceLock values are not
    // dropped at shutdown and would otherwise leak one directory per process.
    drop(extracted);
    Ok(Native {
        api,
        _library: library,
        backend: BackendKind::parse(backend.name).unwrap(),
    })
}

fn extract(backend: &EmbeddedBackend) -> Result<(PathBuf, ExtractedLibrary)> {
    let root = std::env::temp_dir();
    let process = std::process::id();
    let extension = if cfg!(target_os = "macos") {
        "dylib"
    } else {
        "so"
    };
    for _ in 0..64 {
        let sequence = EXTRACTION_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let directory = root.join(format!(
            "stride-align-rust-{}-{process}-{sequence}",
            env!("CARGO_PKG_VERSION")
        ));
        match fs::create_dir(&directory) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))?;
                }
                let path = directory.join(format!(
                    "libstride_align_rust_{}.{}",
                    backend.name, extension
                ));
                let write_result = (|| -> std::io::Result<()> {
                    let mut file = OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&path)?;
                    file.write_all(backend.bytes)?;
                    file.sync_all()?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        file.set_permissions(fs::Permissions::from_mode(0o700))?;
                    }
                    Ok(())
                })();
                if let Err(error) = write_result {
                    let _ = fs::remove_dir_all(&directory);
                    return Err(error.into());
                }
                return Ok((path, ExtractedLibrary { directory }));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Err(Error::new(
        "could not reserve a temporary native-library directory",
    ))
}

fn detector_candidates(generic: &Native) -> Result<Vec<String>> {
    type DetectorFn = unsafe extern "C" fn() -> *const c_char;
    let function = unsafe {
        *generic
            ._library
            .get::<DetectorFn>(b"stride_rust_backend_candidates\0")
            .map_err(|error| Error::new(format!("portable detector symbol is missing: {error}")))?
    };
    let pointer = unsafe { function() };
    if pointer.is_null() {
        return Err(Error::new(
            "portable detector returned a null candidate list",
        ));
    }
    let value = unsafe { CStr::from_ptr(pointer) }
        .to_str()
        .map_err(|_| Error::new("portable detector returned non-UTF-8 backend names"))?;
    let candidates = value
        .split(',')
        .filter(|candidate| !candidate.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if candidates.last().map(String::as_str) != Some("generic") {
        return Err(Error::new(
            "portable detector did not include the generic fallback",
        ));
    }
    for candidate in &candidates {
        if embedded(candidate).is_none() {
            return Err(Error::new(format!(
                "portable detector selected unpackaged backend {candidate:?}"
            )));
        }
    }
    Ok(candidates)
}

struct PackedStrings {
    data: Vec<u8>,
    offsets: Vec<usize>,
}

impl PackedStrings {
    fn new(values: &[&str]) -> Result<Self> {
        let total = values.iter().try_fold(0usize, |total, value| {
            total
                .checked_add(value.len())
                .ok_or_else(|| Error::new("string collection is too large"))
        })?;
        let mut data = Vec::with_capacity(total);
        let mut offsets = Vec::with_capacity(values.len() + 1);
        offsets.push(0);
        for value in values {
            data.extend_from_slice(value.as_bytes());
            offsets.push(data.len());
        }
        Ok(Self { data, offsets })
    }

    fn view(&self) -> FfiStrings {
        FfiStrings {
            data: if self.data.is_empty() {
                ptr::null()
            } else {
                self.data.as_ptr().cast()
            },
            data_size: self.data.len(),
            offsets: self.offsets.as_ptr(),
            count: self.offsets.len() - 1,
        }
    }
}

struct PackedDoubleSequences {
    data: Vec<f64>,
    offsets: Vec<usize>,
}

impl PackedDoubleSequences {
    fn new(values: &[&[f64]]) -> Result<Self> {
        let total = values.iter().try_fold(0usize, |total, value| {
            total
                .checked_add(value.len())
                .ok_or_else(|| Error::new("DTW target collection is too large"))
        })?;
        let mut data = Vec::with_capacity(total);
        let mut offsets = Vec::with_capacity(values.len() + 1);
        offsets.push(0);
        for value in values {
            data.extend_from_slice(value);
            offsets.push(data.len());
        }
        Ok(Self { data, offsets })
    }

    fn view(&self) -> FfiDoubleSequences {
        FfiDoubleSequences {
            data: if self.data.is_empty() {
                ptr::null()
            } else {
                self.data.as_ptr()
            },
            data_size: self.data.len(),
            offsets: self.offsets.as_ptr(),
            count: self.offsets.len() - 1,
        }
    }
}

fn ffi_string(value: &str) -> FfiString {
    FfiString {
        data: if value.is_empty() {
            ptr::null()
        } else {
            value.as_ptr().cast()
        },
        size: value.len(),
    }
}

unsafe fn status(operation: &str, code: c_int, error: &mut FfiBytes, api: &Api) -> Result<()> {
    if code == 0 {
        if !error.data.is_null() {
            (api.free)(error.data.cast());
            *error = FfiBytes::EMPTY;
        }
        return Ok(());
    }
    let message = take_bytes(error, api).unwrap_or_else(|failure| failure.message().to_owned());
    Err(Error::new(format!("{operation}: {message}")))
}

unsafe fn copy_bytes(value: FfiBytes) -> Result<Vec<u8>> {
    if value.size == 0 {
        return Ok(Vec::new());
    }
    if value.data.is_null() {
        return Err(Error::new("native byte result has null data"));
    }
    Ok(slice::from_raw_parts(value.data.cast::<u8>(), value.size).to_vec())
}

unsafe fn take_bytes(value: &mut FfiBytes, api: &Api) -> Result<String> {
    let bytes = copy_bytes(*value);
    (api.free)(value.data.cast());
    *value = FfiBytes::EMPTY;
    String::from_utf8(bytes?).map_err(|_| Error::new("native string result is not UTF-8"))
}

unsafe fn take_doubles(value: &mut FfiDoubles, api: &Api) -> Result<Vec<f64>> {
    let result = if value.size == 0 {
        Vec::new()
    } else if value.data.is_null() {
        return Err(Error::new("native floating-point result has null data"));
    } else {
        slice::from_raw_parts(value.data, value.size).to_vec()
    };
    (api.free)(value.data.cast());
    *value = FfiDoubles::EMPTY;
    Ok(result)
}

unsafe fn take_uints(value: &mut FfiUints, api: &Api) -> Result<Vec<u64>> {
    let result = if value.size == 0 {
        Vec::new()
    } else if value.data.is_null() {
        return Err(Error::new("native integer result has null data"));
    } else {
        slice::from_raw_parts(value.data, value.size).to_vec()
    };
    (api.free)(value.data.cast());
    *value = FfiUints::EMPTY;
    Ok(result)
}

unsafe fn take_string_list(value: &mut FfiStringList, api: &Api) -> Result<Vec<String>> {
    let result = (|| {
        if value.count == 0 {
            if value.data_size != 0 {
                return Err(Error::new("empty native string list has data"));
            }
            return Ok(Vec::new());
        }
        if value.offsets.is_null() || (value.data.is_null() && value.data_size != 0) {
            return Err(Error::new("native string list has null storage"));
        }
        let offsets = slice::from_raw_parts(value.offsets, value.count + 1);
        if offsets[0] != 0 || offsets[value.count] != value.data_size {
            return Err(Error::new(
                "native string-list offsets do not cover its data",
            ));
        }
        let data = if value.data_size == 0 {
            &[][..]
        } else {
            slice::from_raw_parts(value.data.cast::<u8>(), value.data_size)
        };
        offsets
            .windows(2)
            .map(|range| {
                if range[0] > range[1] || range[1] > data.len() {
                    return Err(Error::new("native string-list offsets are invalid"));
                }
                std::str::from_utf8(&data[range[0]..range[1]])
                    .map(str::to_owned)
                    .map_err(|_| Error::new("native string-list value is not UTF-8"))
            })
            .collect()
    })();
    (api.free)(value.data.cast());
    (api.free)(value.offsets.cast());
    *value = FfiStringList::EMPTY;
    result
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RawMatch {
    pub(crate) score: f64,
    pub(crate) index: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RawPairMatch {
    pub(crate) score: f64,
    pub(crate) query_index: usize,
    pub(crate) target_index: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RawAlignmentPath {
    pub(crate) score: i64,
    pub(crate) query_start: usize,
    pub(crate) query_end: usize,
    pub(crate) target_start: usize,
    pub(crate) target_end: usize,
    pub(crate) operations: String,
    pub(crate) cigar: String,
    pub(crate) matches: usize,
    pub(crate) mismatches: usize,
    pub(crate) insertions: usize,
    pub(crate) deletions: usize,
    pub(crate) aligned_length: usize,
    pub(crate) aligned_query: String,
    pub(crate) aligned_target: String,
}

unsafe fn take_path(value: &mut FfiAlignmentPath, api: &Api) -> Result<RawAlignmentPath> {
    let result = (|| {
        Ok(RawAlignmentPath {
            score: value.score,
            query_start: value.query_start,
            query_end: value.query_end,
            target_start: value.target_start,
            target_end: value.target_end,
            operations: String::from_utf8(copy_bytes(value.operations)?)
                .map_err(|_| Error::new("native path operations are not UTF-8"))?,
            cigar: String::from_utf8(copy_bytes(value.cigar)?)
                .map_err(|_| Error::new("native path CIGAR is not UTF-8"))?,
            matches: value.matches,
            mismatches: value.mismatches,
            insertions: value.insertions,
            deletions: value.deletions,
            aligned_length: value.aligned_length,
            aligned_query: String::from_utf8(copy_bytes(value.aligned_query)?)
                .map_err(|_| Error::new("native aligned query is not UTF-8"))?,
            aligned_target: String::from_utf8(copy_bytes(value.aligned_target)?)
                .map_err(|_| Error::new("native aligned target is not UTF-8"))?,
        })
    })();
    (api.free_path)(value);
    result
}

pub(crate) fn score(
    scorer: i32,
    query: &str,
    target: &str,
    options: NativeScoreOptions,
) -> Result<f64> {
    let native = native()?;
    let mut output = 0.0;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.score)(
            scorer,
            ffi_string(query),
            ffi_string(target),
            options,
            &mut output,
            &mut error,
        )
    };
    unsafe { status("score", code, &mut error, &native.api)? };
    Ok(output)
}

pub(crate) fn scores(
    scorer: i32,
    query: &str,
    targets: &[&str],
    options: NativeScoreOptions,
) -> Result<Vec<f64>> {
    let native = native()?;
    let targets = PackedStrings::new(targets)?;
    let mut output = FfiDoubles::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.scores)(
            scorer,
            ffi_string(query),
            targets.view(),
            options,
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("scores", code, &mut error, &native.api)?;
        take_doubles(&mut output, &native.api)
    }
}

pub(crate) fn score_cutoff(
    scorer: i32,
    query: &str,
    target: &str,
    distance: Option<i64>,
    similarity: Option<f64>,
) -> Result<f64> {
    let native = native()?;
    let mut output = 0.0;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.score_cutoff)(
            scorer,
            ffi_string(query),
            ffi_string(target),
            distance.unwrap_or(-1),
            similarity.unwrap_or(-1.0),
            &mut output,
            &mut error,
        )
    };
    unsafe { status("score_cutoff", code, &mut error, &native.api)? };
    Ok(output)
}

pub(crate) fn scores_cutoff(
    scorer: i32,
    query: &str,
    targets: &[&str],
    distance: Option<i64>,
    similarity: Option<f64>,
) -> Result<Vec<f64>> {
    let native = native()?;
    let targets = PackedStrings::new(targets)?;
    let mut output = FfiDoubles::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.scores_cutoff)(
            scorer,
            ffi_string(query),
            targets.view(),
            distance.unwrap_or(-1),
            similarity.unwrap_or(-1.0),
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("scores_cutoff", code, &mut error, &native.api)?;
        take_doubles(&mut output, &native.api)
    }
}

pub(crate) fn top_k(
    scorer: i32,
    query: &str,
    targets: &[&str],
    k: usize,
    options: NativeScoreOptions,
    skip_invalid_hamming: bool,
) -> Result<Vec<RawMatch>> {
    let native = native()?;
    let targets = PackedStrings::new(targets)?;
    let mut output = FfiRankedMatches::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.top_k)(
            scorer,
            ffi_string(query),
            targets.view(),
            k,
            options,
            i32::from(skip_invalid_hamming),
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("top_k", code, &mut error, &native.api)?;
        let result = if output.size == 0 {
            Vec::new()
        } else if output.data.is_null() {
            return Err(Error::new("native top-k result has null data"));
        } else {
            slice::from_raw_parts(output.data, output.size)
                .iter()
                .map(|value| RawMatch {
                    score: value.score,
                    index: value.index,
                })
                .collect()
        };
        (native.api.free)(output.data.cast());
        Ok(result)
    }
}

pub(crate) fn cdist(
    scorer: i32,
    queries: &[&str],
    targets: &[&str],
    options: NativeScoreOptions,
) -> Result<Vec<Vec<f64>>> {
    let native = native()?;
    let packed_queries = PackedStrings::new(queries)?;
    let packed_targets = PackedStrings::new(targets)?;
    let mut output = FfiDoubles::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.cdist)(
            scorer,
            packed_queries.view(),
            packed_targets.view(),
            options,
            &mut output,
            &mut error,
        )
    };
    unsafe { status("cdist", code, &mut error, &native.api)? };
    unsafe { take_matrix(output, queries.len(), targets.len(), &native.api) }
}

pub(crate) fn cdist_above_threshold(
    scorer: i32,
    queries: &[&str],
    targets: &[&str],
    threshold: f64,
    options: NativeScoreOptions,
) -> Result<Vec<RawPairMatch>> {
    let native = native()?;
    let packed_queries = PackedStrings::new(queries)?;
    let packed_targets = PackedStrings::new(targets)?;
    let mut output = FfiMatrixMatches::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.cdist_above_threshold)(
            scorer,
            packed_queries.view(),
            packed_targets.view(),
            threshold,
            options,
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("cdist_above_threshold", code, &mut error, &native.api)?;
        take_pair_matches(&mut output, &native.api)
    }
}

pub(crate) fn cdist_top_k(
    scorer: i32,
    queries: &[&str],
    targets: &[&str],
    k: usize,
    reject_duplicates: bool,
    options: NativeScoreOptions,
) -> Result<Vec<RawPairMatch>> {
    let native = native()?;
    let packed_queries = PackedStrings::new(queries)?;
    let packed_targets = PackedStrings::new(targets)?;
    let mut output = FfiMatrixMatches::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.cdist_top_k)(
            scorer,
            packed_queries.view(),
            packed_targets.view(),
            k,
            i32::from(reject_duplicates),
            options,
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("cdist_top_k", code, &mut error, &native.api)?;
        take_pair_matches(&mut output, &native.api)
    }
}

pub(crate) fn cdist_top_k_per_query(
    scorer: i32,
    queries: &[&str],
    targets: &[&str],
    k: usize,
    options: NativeScoreOptions,
) -> Result<Vec<Vec<RawMatch>>> {
    let native = native()?;
    let packed_queries = PackedStrings::new(queries)?;
    let packed_targets = PackedStrings::new(targets)?;
    let mut output = FfiGroupedMatches::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.cdist_top_k_per_query)(
            scorer,
            packed_queries.view(),
            packed_targets.view(),
            k,
            options,
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("cdist_top_k_per_query", code, &mut error, &native.api)?;
        let result = (|| {
            if output.query_count == 0 {
                return Ok(Vec::new());
            }
            if output.offsets.is_null() || (output.data.is_null() && output.data_size != 0) {
                return Err(Error::new("native grouped top-k result has null storage"));
            }
            let offsets = slice::from_raw_parts(output.offsets, output.query_count + 1);
            if offsets[0] != 0 || offsets[output.query_count] != output.data_size {
                return Err(Error::new("native grouped top-k offsets are invalid"));
            }
            let values = if output.data_size == 0 {
                &[][..]
            } else {
                slice::from_raw_parts(output.data, output.data_size)
            };
            offsets
                .windows(2)
                .map(|range| {
                    if range[0] > range[1] || range[1] > values.len() {
                        return Err(Error::new("native grouped top-k offsets are invalid"));
                    }
                    Ok(values[range[0]..range[1]]
                        .iter()
                        .map(|value| RawMatch {
                            score: value.score,
                            index: value.index,
                        })
                        .collect())
                })
                .collect()
        })();
        (native.api.free)(output.data.cast());
        (native.api.free)(output.offsets.cast());
        result
    }
}

unsafe fn take_pair_matches(output: &mut FfiMatrixMatches, api: &Api) -> Result<Vec<RawPairMatch>> {
    let result = if output.size == 0 {
        Vec::new()
    } else if output.data.is_null() {
        return Err(Error::new("native matrix-match result has null data"));
    } else {
        slice::from_raw_parts(output.data, output.size)
            .iter()
            .map(|value| RawPairMatch {
                score: value.score,
                query_index: value.query_index,
                target_index: value.target_index,
            })
            .collect()
    };
    (api.free)(output.data.cast());
    *output = FfiMatrixMatches::EMPTY;
    Ok(result)
}

unsafe fn take_matrix(
    value: FfiDoubles,
    rows: usize,
    columns: usize,
    api: &Api,
) -> Result<Vec<Vec<f64>>> {
    struct Buffer<'a> {
        value: FfiDoubles,
        api: &'a Api,
    }
    impl Drop for Buffer<'_> {
        fn drop(&mut self) {
            unsafe { (self.api.free)(self.value.data.cast()) };
        }
    }
    let buffer = Buffer { value, api };
    let expected = rows
        .checked_mul(columns)
        .ok_or_else(|| Error::new("matrix result dimensions overflow"))?;
    if buffer.value.size != expected {
        return Err(Error::new(format!(
            "native matrix result has {} values, expected {expected}",
            buffer.value.size
        )));
    }
    if expected == 0 {
        return Ok((0..rows).map(|_| Vec::new()).collect());
    }
    if buffer.value.data.is_null() {
        return Err(Error::new("native matrix result has null data"));
    }
    let flat = slice::from_raw_parts(buffer.value.data, expected);
    Ok(flat.chunks(columns).map(<[f64]>::to_vec).collect())
}

pub(crate) fn pair_number(
    operation: i32,
    query: &str,
    target: &str,
    integer_option: usize,
    string_option: &str,
    bool_option: bool,
) -> Result<f64> {
    let native = native()?;
    let mut output = 0.0;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.pair_number)(
            operation,
            ffi_string(query),
            ffi_string(target),
            integer_option,
            ffi_string(string_option),
            i32::from(bool_option),
            &mut output,
            &mut error,
        )
    };
    unsafe { status("pair_number", code, &mut error, &native.api)? };
    Ok(output)
}

pub(crate) fn pair_numbers(
    operation: i32,
    query: &str,
    targets: &[&str],
    integer_option: usize,
    string_option: &str,
    bool_option: bool,
) -> Result<Vec<f64>> {
    let native = native()?;
    let targets = PackedStrings::new(targets)?;
    let mut output = FfiDoubles::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.pair_numbers)(
            operation,
            ffi_string(query),
            targets.view(),
            integer_option,
            ffi_string(string_option),
            i32::from(bool_option),
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("pair_numbers", code, &mut error, &native.api)?;
        take_doubles(&mut output, &native.api)
    }
}

pub(crate) fn lcs_substring(query: &str, target: &str) -> Result<String> {
    let native = native()?;
    let mut output = FfiBytes::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.lcs_substring)(
            ffi_string(query),
            ffi_string(target),
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("lcs_substring", code, &mut error, &native.api)?;
        take_bytes(&mut output, &native.api)
    }
}

pub(crate) fn lcs_substrings(query: &str, targets: &[&str]) -> Result<Vec<String>> {
    let native = native()?;
    let targets = PackedStrings::new(targets)?;
    let mut output = FfiStringList::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.lcs_substrings)(ffi_string(query), targets.view(), &mut output, &mut error)
    };
    unsafe {
        status("lcs_substrings", code, &mut error, &native.api)?;
        take_string_list(&mut output, &native.api)
    }
}

pub(crate) fn pair_bool(operation: i32, query: &str, target: &str, variant: i32) -> Result<bool> {
    let native = native()?;
    let mut output = 0;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.pair_bool)(
            operation,
            ffi_string(query),
            ffi_string(target),
            variant,
            &mut output,
            &mut error,
        )
    };
    unsafe { status("pair_bool", code, &mut error, &native.api)? };
    Ok(output != 0)
}

pub(crate) fn pair_bools(
    operation: i32,
    query: &str,
    targets: &[&str],
    variant: i32,
) -> Result<Vec<bool>> {
    let native = native()?;
    let targets = PackedStrings::new(targets)?;
    let mut output = FfiUints::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.pair_bools)(
            operation,
            ffi_string(query),
            targets.view(),
            variant,
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("pair_bools", code, &mut error, &native.api)?;
        Ok(take_uints(&mut output, &native.api)?
            .into_iter()
            .map(|value| value != 0)
            .collect())
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn unary_string(
    operation: i32,
    input: &str,
    integer_option_a: i64,
    integer_option_b: i64,
    bool_option_a: bool,
    bool_option_b: bool,
) -> Result<String> {
    let native = native()?;
    let mut output = FfiBytes::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.unary_string)(
            operation,
            ffi_string(input),
            integer_option_a,
            integer_option_b,
            i32::from(bool_option_a),
            i32::from(bool_option_b),
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("unary_string", code, &mut error, &native.api)?;
        take_bytes(&mut output, &native.api)
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn unary_strings(
    operation: i32,
    inputs: &[&str],
    integer_option_a: i64,
    integer_option_b: i64,
    bool_option_a: bool,
    bool_option_b: bool,
) -> Result<Vec<String>> {
    let native = native()?;
    let inputs = PackedStrings::new(inputs)?;
    let mut output = FfiStringList::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.unary_strings)(
            operation,
            inputs.view(),
            integer_option_a,
            integer_option_b,
            i32::from(bool_option_a),
            i32::from(bool_option_b),
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("unary_strings", code, &mut error, &native.api)?;
        take_string_list(&mut output, &native.api)
    }
}

pub(crate) fn double_metaphone(
    input: &str,
    maximum_length: usize,
    variant: i32,
) -> Result<(String, String)> {
    let native = native()?;
    let mut primary = FfiBytes::EMPTY;
    let mut alternate = FfiBytes::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.double_metaphone)(
            ffi_string(input),
            maximum_length,
            variant,
            &mut primary,
            &mut alternate,
            &mut error,
        )
    };
    unsafe {
        status("double_metaphone", code, &mut error, &native.api)?;
        let primary_result = take_bytes(&mut primary, &native.api);
        let alternate_result = take_bytes(&mut alternate, &native.api);
        Ok((primary_result?, alternate_result?))
    }
}

pub(crate) fn double_metaphones(
    inputs: &[&str],
    maximum_length: usize,
    variant: i32,
) -> Result<Vec<(String, String)>> {
    let native = native()?;
    let inputs = PackedStrings::new(inputs)?;
    let mut primary = FfiStringList::EMPTY;
    let mut alternate = FfiStringList::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.double_metaphones)(
            inputs.view(),
            maximum_length,
            variant,
            &mut primary,
            &mut alternate,
            &mut error,
        )
    };
    unsafe {
        status("double_metaphones", code, &mut error, &native.api)?;
        let primary_result = take_string_list(&mut primary, &native.api);
        let alternate_result = take_string_list(&mut alternate, &native.api);
        let primary = primary_result?;
        let alternate = alternate_result?;
        if primary.len() != alternate.len() {
            return Err(Error::new("double-metaphone result lengths differ"));
        }
        Ok(primary.into_iter().zip(alternate).collect())
    }
}

pub(crate) fn dtw(
    query: &[f64],
    target: &[f64],
    window: f64,
    distance_kind: i32,
    score_cutoff: f64,
) -> Result<f64> {
    let native = native()?;
    let mut output = 0.0;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.dtw)(
            query.as_ptr(),
            query.len(),
            target.as_ptr(),
            target.len(),
            window,
            distance_kind,
            score_cutoff,
            &mut output,
            &mut error,
        )
    };
    unsafe { status("dtw", code, &mut error, &native.api)? };
    Ok(output)
}

pub(crate) fn dtw_distances(
    query: &[f64],
    targets: &[&[f64]],
    window: f64,
    distance_kind: i32,
    score_cutoff: f64,
) -> Result<Vec<f64>> {
    let native = native()?;
    let targets = PackedDoubleSequences::new(targets)?;
    let mut output = FfiDoubles::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.dtw_distances)(
            query.as_ptr(),
            query.len(),
            targets.view(),
            window,
            distance_kind,
            score_cutoff,
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("dtw_distances", code, &mut error, &native.api)?;
        take_doubles(&mut output, &native.api)
    }
}

pub(crate) fn alignment_path(
    local: bool,
    query: &str,
    target: &str,
    options: NativeScoreOptions,
) -> Result<RawAlignmentPath> {
    let native = native()?;
    let mut output = FfiAlignmentPath::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.alignment_path)(
            i32::from(local),
            ffi_string(query),
            ffi_string(target),
            options,
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("alignment_path", code, &mut error, &native.api)?;
        take_path(&mut output, &native.api)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RawMatrix {
    pub(crate) name: String,
    pub(crate) alphabet: String,
    pub(crate) wildcard_index: usize,
    pub(crate) gap_score: i64,
    pub(crate) gap_open_score: i64,
    pub(crate) gap_extend_score: i64,
    pub(crate) has_affine: bool,
    pub(crate) values: Vec<i8>,
}

pub(crate) struct MatrixRef<'a> {
    pub(crate) name: &'a str,
    pub(crate) alphabet: &'a str,
    pub(crate) wildcard_index: usize,
    pub(crate) gap_score: i64,
    pub(crate) gap_open_score: i64,
    pub(crate) gap_extend_score: i64,
    pub(crate) has_affine: bool,
    pub(crate) values: &'a [i8],
}

impl MatrixRef<'_> {
    fn view(&self) -> FfiMatrixView {
        FfiMatrixView {
            name: ffi_string(self.name),
            alphabet: ffi_string(self.alphabet),
            wildcard_index: self.wildcard_index,
            gap_score: self.gap_score,
            gap_open_score: self.gap_open_score,
            gap_extend_score: self.gap_extend_score,
            has_affine: i32::from(self.has_affine),
            values: if self.values.is_empty() {
                ptr::null()
            } else {
                self.values.as_ptr()
            },
            values_size: self.values.len(),
        }
    }
}

pub(crate) fn matrix_available() -> Result<Vec<String>> {
    let native = native()?;
    let mut output = FfiStringList::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe { (native.api.matrix_available)(&mut output, &mut error) };
    unsafe {
        status("matrix_available", code, &mut error, &native.api)?;
        take_string_list(&mut output, &native.api)
    }
}

pub(crate) fn matrix_get(name: &str) -> Result<RawMatrix> {
    let native = native()?;
    let mut output = FfiMatrixData::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe { (native.api.matrix_get)(ffi_string(name), &mut output, &mut error) };
    unsafe {
        status("matrix_get", code, &mut error, &native.api)?;
        let result = (|| {
            let name = String::from_utf8(copy_bytes(output.name)?)
                .map_err(|_| Error::new("native matrix name is not UTF-8"))?;
            let alphabet = String::from_utf8(copy_bytes(output.alphabet)?)
                .map_err(|_| Error::new("native matrix alphabet is not UTF-8"))?;
            let values = if output.values_size == 0 {
                Vec::new()
            } else if output.values.is_null() {
                return Err(Error::new("native matrix values are null"));
            } else {
                slice::from_raw_parts(output.values, output.values_size).to_vec()
            };
            Ok(RawMatrix {
                name,
                alphabet,
                wildcard_index: output.wildcard_index,
                gap_score: output.gap_score,
                gap_open_score: output.gap_open_score,
                gap_extend_score: output.gap_extend_score,
                has_affine: output.has_affine != 0,
                values,
            })
        })();
        (native.api.free_matrix)(&mut output);
        result
    }
}

pub(crate) fn matrix_step_limit(matrix: MatrixRef<'_>, open: i64, extend: i64) -> Result<i64> {
    let native = native()?;
    let mut output = 0;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.matrix_step_limit)(matrix.view(), open, extend, &mut output, &mut error)
    };
    unsafe { status("matrix_score_step_limit", code, &mut error, &native.api)? };
    Ok(output)
}

pub(crate) fn matrix_encode(matrix: MatrixRef<'_>, input: &str) -> Result<Vec<u16>> {
    let native = native()?;
    let mut output = FfiUints::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.matrix_encode)(matrix.view(), ffi_string(input), &mut output, &mut error)
    };
    unsafe {
        status("matrix_encode", code, &mut error, &native.api)?;
        take_uints(&mut output, &native.api)?
            .into_iter()
            .map(|value| {
                u16::try_from(value)
                    .map_err(|_| Error::new("native matrix index does not fit in u16"))
            })
            .collect()
    }
}

pub(crate) fn matrix_score(
    local: bool,
    matrix: MatrixRef<'_>,
    query: &str,
    target: &str,
    open: i64,
    extend: i64,
) -> Result<i64> {
    let native = native()?;
    let mut output = 0;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.matrix_score)(
            i32::from(local),
            matrix.view(),
            ffi_string(query),
            ffi_string(target),
            open,
            extend,
            &mut output,
            &mut error,
        )
    };
    unsafe { status("matrix_score", code, &mut error, &native.api)? };
    Ok(output)
}

pub(crate) fn matrix_cdist(
    local: bool,
    matrix: MatrixRef<'_>,
    queries: &[&str],
    targets: &[&str],
    open: i64,
    extend: i64,
) -> Result<Vec<Vec<f64>>> {
    let native = native()?;
    let queries_packed = PackedStrings::new(queries)?;
    let targets_packed = PackedStrings::new(targets)?;
    let mut output = FfiDoubles::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.matrix_cdist)(
            i32::from(local),
            matrix.view(),
            queries_packed.view(),
            targets_packed.view(),
            open,
            extend,
            &mut output,
            &mut error,
        )
    };
    unsafe { status("matrix_cdist", code, &mut error, &native.api)? };
    unsafe { take_matrix(output, queries.len(), targets.len(), &native.api) }
}

pub(crate) enum MatrixSelection {
    Threshold(f64),
    TopK(usize),
    PerQuery(usize),
}

pub(crate) fn matrix_select(
    local: bool,
    matrix: MatrixRef<'_>,
    queries: &[&str],
    targets: &[&str],
    gaps: (i64, i64),
    selection: MatrixSelection,
) -> Result<Vec<RawPairMatch>> {
    let (mode, k, threshold) = match selection {
        MatrixSelection::Threshold(value) => (0, 0, value),
        MatrixSelection::TopK(0) | MatrixSelection::PerQuery(0) => return Ok(Vec::new()),
        MatrixSelection::TopK(k) => (1, k, 0.0),
        MatrixSelection::PerQuery(k) => (2, k, 0.0),
    };
    let native = native()?;
    let queries = PackedStrings::new(queries)?;
    let targets = PackedStrings::new(targets)?;
    let mut output = FfiMatrixMatches::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.matrix_select)(
            i32::from(local),
            matrix.view(),
            queries.view(),
            targets.view(),
            gaps.0,
            gaps.1,
            mode,
            k,
            threshold,
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("matrix_select", code, &mut error, &native.api)?;
        take_pair_matches(&mut output, &native.api)
    }
}

pub(crate) fn matrix_path(
    local: bool,
    matrix: MatrixRef<'_>,
    query: &str,
    target: &str,
    open: i64,
    extend: i64,
) -> Result<RawAlignmentPath> {
    let native = native()?;
    let mut output = FfiAlignmentPath::EMPTY;
    let mut error = FfiBytes::EMPTY;
    let code = unsafe {
        (native.api.matrix_path)(
            i32::from(local),
            matrix.view(),
            ffi_string(query),
            ffi_string(target),
            open,
            extend,
            &mut output,
            &mut error,
        )
    };
    unsafe {
        status("matrix_path", code, &mut error, &native.api)?;
        take_path(&mut output, &native.api)
    }
}
