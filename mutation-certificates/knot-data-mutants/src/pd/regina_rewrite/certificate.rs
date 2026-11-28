#[cfg(test)]
use super::checked_ceiling;
use super::diagram::{signature, PdSignature, SignatureOptions};
use super::moves::{MoveFamily, MoveGenerator};
use super::{Error, Result};
use knot_data::pd::PD;

/// A Reidemeister move at a zero-based slot of its family on the current PD.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CertificateMove {
    #[serde(rename = "move")]
    pub family: MoveFamily,
    pub slot: u64,
}

pub(crate) fn diagram_key(pd: &PD) -> Result<PdSignature> {
    signature(pd, SignatureOptions::default())
}

/// Translate a known move edge to a placement on the current PD.
pub(crate) fn append_move(
    pd: &mut PD,
    family: MoveFamily,
    target: &PdSignature,
    path: &mut Vec<CertificateMove>,
) -> Result<()> {
    let generator = MoveGenerator::new(pd)?;
    for slot in 0..generator.len(family) {
        if let Some(next) = generator.candidate(family, slot)? {
            if diagram_key(&next)? == *target {
                path.push(CertificateMove { family, slot });
                *pd = next;
                return Ok(());
            }
        }
    }
    Err(Error::CertificatePlacement)
}

/// Check the generated moves, crossing ceiling and endpoint in the tests.
#[cfg(test)]
pub fn verify_certificate(
    from: &PD,
    to: &PD,
    height: usize,
    path: &[CertificateMove],
) -> Result<()> {
    let ceiling = checked_ceiling(from.len(), height)?;
    let target = diagram_key(to)?;
    let mut pd = from.clone();
    for (index, movement) in path.iter().enumerate() {
        let step = index + 1;
        pd = MoveGenerator::new(&pd)?
            .candidate(movement.family, movement.slot)?
            .ok_or(Error::CertificateMove(step))?;
        if pd.len() > ceiling {
            return Err(Error::CertificateHeight(step));
        }
    }
    if diagram_key(&pd)? != target {
        return Err(Error::CertificateTarget);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn certificates_require_legal_moves_and_matching_endpoints() {
        let empty = PD::new();
        let curl: PD = vec![[1, 1, 2, 2]].into();
        let movement = CertificateMove {
            family: MoveFamily::AddR1,
            slot: 0,
        };
        assert!(matches!(
            verify_certificate(&empty, &curl, 0, &[movement]),
            Err(Error::CertificateHeight(1))
        ));
        assert!(matches!(
            verify_certificate(
                &empty,
                &curl,
                1,
                &[CertificateMove {
                    slot: 2,
                    ..movement
                }]
            ),
            Err(Error::CertificateMove(1))
        ));
        assert!(matches!(
            verify_certificate(&empty, &curl, 1, &[]),
            Err(Error::CertificateTarget)
        ));
    }
}
