//! Sequential Regina-style rewrite search in RAM with mirrors distinguished.
//! See `README.md` for ordering and result semantics.

mod certificate;
mod diagram;
mod engine;
mod link;
mod moves;
mod regina;

#[cfg(test)]
pub use certificate::verify_certificate;
pub use certificate::CertificateMove;
pub use engine::{Knot, Rewrite};

use knot_data::pd::reidemeister::ReidemeisterError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Reidemeister(#[from] ReidemeisterError),
    #[error("PD has more than one knot component")]
    Components,
    #[error("PD is not a classical planar diagram ({faces} faces for {crossings} crossings)")]
    NonPlanar { faces: usize, crossings: usize },
    #[error("invalid Regina binary signature: {0}")]
    Encoding(&'static str),
    #[error("height must be finite, nonnegative, and increase monotonically")]
    Height,
    #[error("height exceeds the PD crossing limit")]
    CrossingLimit,
    #[error("result cursor is out of range")]
    Limit,
    #[error("no retained certificate path for this seed and result")]
    CertificateUnavailable,
    #[error("certificate ends at a different diagram from the target")]
    CertificateTarget,
    #[error("certificate move has no matching placement on the current diagram")]
    CertificatePlacement,
    #[cfg(test)]
    #[error("invalid Reidemeister move: {0}")]
    InvalidMove(&'static str),
    #[cfg(test)]
    #[error("certificate move {0} exceeds the crossing ceiling")]
    CertificateHeight(usize),
    #[cfg(test)]
    #[error("certificate move {0} is invalid on the current diagram")]
    CertificateMove(usize),
}

pub type Result<T> = std::result::Result<T, Error>;

fn checked_ceiling(original: usize, height: usize) -> Result<usize> {
    original
        .checked_add(height)
        // PD labels are i32; leave room for four fresh labels in a local move.
        .filter(|&c| c <= (i32::MAX as usize - 4) / 2)
        .ok_or(Error::CrossingLimit)
}

#[cfg(test)]
mod pd_tests;
#[cfg(test)]
mod tests;
