use crate::error::Result;
use crate::ffi;

/// Canonical runtime backend names.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BackendKind {
    Generic,
    Swar,
    Sse41,
    Avx2,
    Avx512BwVl,
    Avx10_256,
    Avx10_512,
    Neon,
    Sve,
    Sve2,
    Lsx,
    Lasx,
    Vsx,
    Rvv,
}

impl BackendKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::Swar => "swar",
            Self::Sse41 => "sse41",
            Self::Avx2 => "avx2",
            Self::Avx512BwVl => "avx512bwvl",
            Self::Avx10_256 => "avx10_256",
            Self::Avx10_512 => "avx10_512",
            Self::Neon => "neon",
            Self::Sve => "sve",
            Self::Sve2 => "sve2",
            Self::Lsx => "lsx",
            Self::Lasx => "lasx",
            Self::Vsx => "vsx",
            Self::Rvv => "rvv",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "generic" => Some(Self::Generic),
            "swar" => Some(Self::Swar),
            "sse41" => Some(Self::Sse41),
            "avx2" => Some(Self::Avx2),
            "avx512bwvl" => Some(Self::Avx512BwVl),
            "avx10_256" => Some(Self::Avx10_256),
            "avx10_512" => Some(Self::Avx10_512),
            "neon" => Some(Self::Neon),
            "sve" => Some(Self::Sve),
            "sve2" => Some(Self::Sve2),
            "lsx" => Some(Self::Lsx),
            "lasx" => Some(Self::Lasx),
            "vsx" => Some(Self::Vsx),
            "rvv" => Some(Self::Rvv),
            _ => None,
        }
    }
}

impl std::fmt::Display for BackendKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Availability record corresponding to the R binding's `BackendRecord`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackendRecord {
    pub kind: BackendKind,
    pub name: &'static str,
    pub compiled: bool,
    pub available: bool,
}

/// Returns the active backend selected on first native use.
pub fn backend() -> Result<BackendKind> {
    ffi::active_backend()
}

/// R-compatible spelling for [`backend`].
pub fn stride_backend() -> Result<BackendKind> {
    backend()
}

/// Returns compatible packaged backends in preference order.
pub fn stride_available_backends() -> Result<Vec<BackendKind>> {
    ffi::compatible_backends()
}

/// Returns records for compatible packaged backends.
pub fn available_backends() -> Result<Vec<BackendRecord>> {
    Ok(stride_available_backends()?
        .into_iter()
        .map(|kind| BackendRecord {
            kind,
            name: kind.as_str(),
            compiled: true,
            available: true,
        })
        .collect())
}

pub fn backend_is_available(kind: BackendKind) -> Result<bool> {
    Ok(stride_available_backends()?.contains(&kind))
}

pub fn detect_best_backend() -> Result<BackendKind> {
    backend()
}
