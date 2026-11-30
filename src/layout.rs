//! Coordinate layout of a point set: the vocabulary shared with
//! `rustqmckl`.

use core::ffi::c_char;

/// Layout of a point set passed to [`crate::Context::set_electron_coord`]
/// or returned by [`crate::Context::nucleus_coord`].
///
/// The variants are QMCkl's two `transp` characters, `'N'` and `'T'`, and
/// carry the same names as `rustqmckl::Layout`, so an engine that
/// evaluates through either crate spells the layout once and converts
/// between the two enums with a two-line `match` (they are distinct types
/// on purpose: neither crate depends on the other).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layout {
    /// `'N'`: the component index is fastest, component `c` of point `p`
    /// at `p * 3 + c`. An array of structures, `[point][3]`; the layout of
    /// the walkers HDF5 and of `[walk][electron][3]`.
    Aos,
    /// `'T'`: the point index is fastest, component `c` of point `p` at
    /// `c * point_num + p`. A structure of arrays, `[3][point]`, i.e. all
    /// the x, then all the y, then all the z.
    Soa,
}

impl Layout {
    /// The uppercase `transp` character the C API expects.
    pub(crate) const fn as_c_char(self) -> c_char {
        match self {
            Layout::Aos => b'N' as c_char,
            Layout::Soa => b'T' as c_char,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chars_are_the_pins() {
        assert_eq!(Layout::Aos.as_c_char(), b'N' as c_char);
        assert_eq!(Layout::Soa.as_c_char(), b'T' as c_char);
    }
}
