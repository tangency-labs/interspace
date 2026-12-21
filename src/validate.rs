//! Exact fixed-point arithmetic for all legal decimal strings.
use crate::{
    Error, Measurement, Reference,
    wire::{Contract, Evidence, Frame, Volume},
};
use std::collections::HashMap;

const ONE: i128 = 1_000_000_000_000_000;
type Result<T> = std::result::Result<T, Error>;

fn require(condition: bool, message: &'static str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(Error::Invalid(message))
    }
}

// At most 30 decimal digits after scaling. This fits in 100 bits.
fn decimal(s: &str) -> Result<i128> {
    let digits = s.strip_prefix('-').unwrap_or(s);
    let (whole, fraction) = match digits.split_once('.') {
        Some((a, b)) if !b.is_empty() => (a, b),
        Some(_) => return Err(Error::Invalid("missing fractional digits")),
        None => (digits, ""),
    };
    require(
        (1..=15).contains(&whole.len())
            && fraction.len() <= 15
            && (whole == "0" || !whole.starts_with('0'))
            && whole
                .bytes()
                .chain(fraction.bytes())
                .all(|b| b.is_ascii_digit()),
        "invalid decimal",
    )?;
    let magnitude = whole
        .bytes()
        .chain(fraction.bytes())
        .fold(0_i128, |x, b| x * 10 + i128::from(b - b'0'))
        * 10_i128.pow(15 - fraction.len() as u32);
    Ok(if s.starts_with('-') {
        -magnitude
    } else {
        magnitude
    })
}

fn identifier(s: &str) -> Result<()> {
    require(
        (1..=64).contains(&s.len())
            && s.as_bytes()[0].is_ascii_alphabetic()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-')),
        "invalid identifier",
    )
}

fn reference(r: &Reference) -> Result<()> {
    identifier(&r.id)?;
    identifier(&r.revision)?;
    require(
        r.sha256.len() == 64
            && r.sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')),
        "invalid sha256",
    )
}

fn vector([x, y, z]: &[String; 3]) -> Result<[i128; 3]> {
    Ok([decimal(x)?, decimal(y)?, decimal(z)?])
}

fn frame(f: &Frame) -> Result<()> {
    vector(&f.origin)?;
    let x = vector(&f.x)?;
    let y = vector(&f.y)?;
    // Bound each component before multiplication. Each dot product has
    // absolute value <= 3 * 10^30, safely within signed i128.
    let dot = |a: [i128; 3], b: [i128; 3]| a.into_iter().zip(b).map(|(u, v)| u * v).sum::<i128>();
    require(
        x.into_iter().chain(y).all(|v| v.abs() <= ONE)
            && dot(x, x) == ONE * ONE
            && dot(y, y) == ONE * ONE
            && dot(x, y) == 0,
        "frame axes must be orthonormal",
    )
}

fn volume(v: &Volume) -> Result<()> {
    require(
        vector(&v.lo)?
            .into_iter()
            .zip(vector(&v.hi)?)
            .all(|(a, b)| a < b),
        "empty volume",
    )
}

pub(super) struct Rule {
    pub id: String,
    pub maximum: bool,
    pub limit: i128,
    pub measurement: Option<(Measurement, i128, i128)>,
}

pub(super) fn rules(c: Contract, e: &mut Evidence, current: bool) -> Result<Vec<Rule>> {
    require(
        c.format == "interspace/1" && e.format == "interspace-evidence/1",
        "wrong document kind",
    )?;
    identifier(&c.id)?;
    identifier(&c.revision)?;
    require(matches!(c.unit.as_str(), "mm" | "m"), "unknown length unit")?;
    require(
        !c.profiles.0.is_empty() && !c.permitted.0.is_empty(),
        "missing required features",
    )?;
    frame(&c.frame.0)?;
    let mut indices = HashMap::new();
    let mut rules = Vec::new();
    let mut add = |id: String, maximum: bool, limit: i128| -> Result<()> {
        identifier(&id)?;
        require(
            limit >= 0 && indices.insert(id.clone(), rules.len()).is_none(),
            "duplicate feature or negative requirement",
        )?;
        rules.push(Rule {
            id,
            maximum,
            limit,
            measurement: None,
        });
        Ok(())
    };
    for p in c.profiles.0 {
        require(
            matches!(p.kind.as_str(), "circular-opening" | "circular-contact")
                && matches!(p.continuity.as_str(), "none" | "G0" | "G1"),
            "unsupported profile",
        )?;
        frame(&p.frame.0)?;
        require(decimal(&p.radius)? > 0, "radius must be positive")?;
        add(p.id, true, decimal(&p.tolerance)?)?;
    }
    for v in c.permitted.0 {
        volume(&v)?;
        add(v.id, false, 0)?;
    }
    for exclusion in c.excluded.0 {
        volume(&exclusion.volume.0)?;
        add(exclusion.volume.0.id, false, decimal(&exclusion.clearance)?)?;
    }

    reference(&e.contract.0)?;
    reference(&e.candidate.0)?;
    for m in e.measurements.0.drain(..) {
        identifier(&m.method)?;
        reference(&m.source)?;
        require(
            matches!(m.level.as_str(), "preview" | "sample" | "enclosure"),
            "unsupported evidence level",
        )?;
        let index = indices
            .remove(&m.id)
            .ok_or(Error::Invalid("unexpected or duplicate measurement"))?;
        let rule = &mut rules[index];
        let (lo, hi) = (decimal(&m.lower)?, decimal(&m.upper)?);
        require(lo <= hi, "reversed enclosure")?;
        require(
            !current || !rule.maximum || lo >= 0,
            "negative profile error",
        )?;
        rule.measurement = Some((m, lo, hi));
    }
    Ok(rules)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_decimal_endpoints() {
        assert_eq!(
            decimal("999999999999999.999999999999999").unwrap(),
            ONE * ONE - 1
        );
        assert_eq!(decimal("-0.000000000000001").unwrap(), -1);
        for s in [
            "-",
            "-00",
            "0.",
            "1e3",
            "+1",
            "1\n",
            "000",
            "1.0000000000000000",
            "1000000000000000",
        ] {
            assert!(decimal(s).is_err(), "{s:?}");
        }
    }
}
