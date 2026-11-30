//! Integration test against the committed `tests/data/h2o.h5` fixture
//! (spec §12, tests 1–10). Public API only.
//!
//! Fixture constants per spec §12: 8 electrons (4 up, 4 down), 3 nuclei,
//! 23 MOs, charges and coordinates as below, V_nn = 6.9836100229298017
//! (exact: the Coulomb sum over the fixture coordinates, and the
//! `nucleus_repulsion` attribute of the file — spec §0.3.2).

#![cfg(feature = "trexio")]
// Spec §12 pins the fixture values at 17 significant digits, verbatim
// from the TREXIO file; the literal's spelling is part of the pin, so
// clippy's value-identical truncation is declined file-wide.
#![allow(clippy::excessive_precision)]

use qmckl::{Context, EeDistance, EnDistance, Error, Layout, MoVgl, NucleusCoord};

const ELECTRON_NUM: usize = 8; // up 4, down 4
const NUCLEUS_NUM: usize = 3;
const MO_NUM: usize = 23;
const CHARGE: [f64; 3] = [6.0, 1.0, 1.0];
const COORD: [[f64; 3]; 3] = [
    [0.0, 0.0, 0.0],
    [1.8088458472840969, 0.0, 0.0],
    [-0.45351009673224491, 1.751071639734189, 0.0],
];
const REPULSION: f64 = 6.9836100229298017;

/// 8 crafted electron coordinates in `[electron][3]` order (spec
/// §12): all x, y, z distinct so that any transpose or permutation
/// changes a value. The point-order test additionally uses
/// `COORDS_B` = `COORDS_A` shifted by +0.3 in x; that array lives in
/// `src/tests.rs`, the only place it is used.
const COORDS_A: [f64; 24] = [
    0.1, 0.2, 0.3, 1.1, -0.4, 0.7, -0.9, 0.8, -1.3, 0.4, 1.6, 0.2, 2.1, 0.1, -0.8, -1.6, -1.1, 0.5,
    0.7, 0.3, 2.2, -0.2, -0.5, -2.4,
];

fn h2o() -> Context {
    Context::from_trexio(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/h2o.h5"))
        .expect("h2o.h5 fixture failed to load")
}

#[test]
fn counts() {
    let ctx = h2o();
    assert_eq!(ctx.electron_num().unwrap(), ELECTRON_NUM);
    assert_eq!(ctx.electron_up_num().unwrap(), 4);
    assert_eq!(ctx.electron_down_num().unwrap(), 4);
    assert_eq!(ctx.nucleus_num().unwrap(), NUCLEUS_NUM);
    assert_eq!(ctx.mo_num().unwrap(), MO_NUM);
}

#[test]
fn nucleus_charge() {
    let ctx = h2o();
    let mut out = [0.0f64; NUCLEUS_NUM];
    ctx.nucleus_charge(&mut out).expect("nucleus_charge");
    assert_eq!(out, CHARGE);
}

/// The same walkers, given as AoS (`[walk][e][3]`) and as SoA
/// (`[walk][3][e]`, the `Layout::Soa` the `qmckl` crate now shares with
/// `rustqmckl`), must evaluate to the same MO VGL buffer.
#[test]
fn layout_soa_matches_aos() {
    let mut ctx = h2o();
    let m = MO_NUM;
    // Two walkers: the second is COORDS_A shifted by +0.3 in x, so a
    // walker-order mistake in the SoA flattening cannot hide.
    let walker_b: Vec<f64> = COORDS_A
        .iter()
        .enumerate()
        .map(|(i, x)| if i % 3 == 0 { x + 0.3 } else { *x })
        .collect();
    let aos: Vec<f64> = COORDS_A.iter().chain(walker_b.iter()).copied().collect();
    let points = aos.len() / 3;
    let aos_s: &[f64] = &aos;
    let soa: Vec<f64> = (0..3)
        .flat_map(|c| (0..points).map(move |p| aos_s[p * 3 + c]))
        .collect();

    ctx.set_electron_coord(Layout::Aos, 2, &aos)
        .expect("set_electron_coord Aos");
    let mut v_aos = vec![0.0f64; points * 5 * m];
    ctx.mo_vgl(&mut v_aos).expect("mo_vgl Aos");

    ctx.set_electron_coord(Layout::Soa, 2, &soa)
        .expect("set_electron_coord Soa");
    let mut v_soa = vec![0.0f64; points * 5 * m];
    ctx.mo_vgl(&mut v_soa).expect("mo_vgl Soa");

    assert_eq!(v_aos, v_soa, "AoS and SoA walkers must agree bit for bit");
}

/// `Layout::Soa` on the nuclei is the transpose of `Layout::Aos`:
/// component `c` of nucleus `i` at `c * n + i`.
#[test]
fn nucleus_coord_soa() {
    let ctx = h2o();
    let n = NUCLEUS_NUM;
    let mut aos = [0.0f64; NUCLEUS_NUM * 3];
    ctx.nucleus_coord(Layout::Aos, &mut aos)
        .expect("nucleus_coord Aos");
    let mut soa = [0.0f64; NUCLEUS_NUM * 3];
    ctx.nucleus_coord(Layout::Soa, &mut soa)
        .expect("nucleus_coord Soa");
    for i in 0..n {
        for c in 0..3 {
            assert_eq!(
                soa[c * n + i],
                aos[3 * i + c],
                "soa component {c} of nucleus {i} is not the transpose of aos"
            );
        }
    }
}

#[test]
fn nucleus_coord_is_n_triplets() {
    let ctx = h2o();
    let mut out = [0.0f64; NUCLEUS_NUM * 3];
    ctx.nucleus_coord(Layout::Aos, &mut out)
        .expect("nucleus_coord");
    for i in 0..NUCLEUS_NUM {
        for a in 0..3 {
            let (got, want) = (out[i * 3 + a], COORD[i][a]);
            assert!(
                (got - want).abs() <= 1e-12,
                "coord[{i}][{a}] = {got}, want {want}"
            );
        }
    }
    // The zero-cost view must agree with the flat buffer.
    let nc = NucleusCoord::new(&out, NUCLEUS_NUM).expect("NucleusCoord::new");
    assert_eq!(nc.nucleus_num(), NUCLEUS_NUM);
    for (i, want) in COORD.iter().enumerate() {
        let got = nc.coord(i);
        assert!(
            (0..3).all(|a| (got[a] - want[a]).abs() <= 1e-12),
            "nc.coord({i}) = {got:?}, want {want:?}"
        );
    }
    // Bit-exact layout pin (spec §12.3): O is at the origin and H1's x
    // is at index 3. A transposed [3][n] layout would put 0.0 at index 3
    // and 1.8088... at index 1 (TREXIO stores the values verbatim).
    assert_eq!(out[0], 0.0);
    assert_eq!(out[3], 1.8088458472840969);
}

#[test]
fn repulsion() {
    let mut ctx = h2o();
    let v = ctx.nucleus_repulsion().expect("nucleus_repulsion");
    assert!(
        (v - REPULSION).abs() < 1e-12,
        "V_nn = {v}, want {REPULSION}"
    );
}

#[test]
fn nn_distance() {
    let mut ctx = h2o();
    let mut out = [0.0f64; NUCLEUS_NUM * NUCLEUS_NUM];
    ctx.nucleus_nn_distance(&mut out)
        .expect("nucleus_nn_distance");
    for i in 0..NUCLEUS_NUM {
        assert_eq!(out[i * NUCLEUS_NUM + i], 0.0, "diagonal not zero");
    }
    // [n][n]; the matrix is symmetric, so the storage order QMCkl writes
    // (column-major per its header) is unambiguous (spec §12.5).
    let d = |i: usize, j: usize| out[i * NUCLEUS_NUM + j];
    assert!(
        (d(0, 1) - 1.8088458472840969).abs() < 1e-12,
        "d01 = {}",
        d(0, 1)
    );
    assert!(
        (d(0, 2) - 1.8088458462012376).abs() < 1e-12,
        "d02 = {}",
        d(0, 2)
    );
    assert!(
        (d(1, 2) - 2.8608576170280573).abs() < 1e-12,
        "d12 = {}",
        d(1, 2)
    );
    assert!((d(0, 1) - d(1, 0)).abs() < 1e-12, "not symmetric (0,1)");
    assert!((d(0, 2) - d(2, 0)).abs() < 1e-12, "not symmetric (0,2)");
    assert!((d(1, 2) - d(2, 1)).abs() < 1e-12, "not symmetric (1,2)");
}

/// `ee_distance` is `[walk][e][e]`: with one walker, every entry
/// equals the Euclidean distance between the corresponding coordinates
/// of `COORDS_A` (all 64 entries, tolerance 1e-12), and the diagonal
/// is exactly zero (spec §12.6).
#[test]
fn ee_distance_layout() {
    let mut ctx = h2o();
    ctx.set_electron_coord(Layout::Aos, 1, &COORDS_A)
        .expect("set_electron_coord");
    let mut out = vec![0.0f64; ELECTRON_NUM * ELECTRON_NUM];
    ctx.ee_distance(&mut out).expect("ee_distance");
    let d = EeDistance::new(&out, 1, ELECTRON_NUM).expect("EeDistance::new");
    assert_eq!(d.walk_num(), 1);
    let r = |i: usize| [COORDS_A[3 * i], COORDS_A[3 * i + 1], COORDS_A[3 * i + 2]];
    for i in 0..ELECTRON_NUM {
        assert_eq!(d.get(0, i, i), 0.0, "ee diagonal [{i}][{i}] not zero");
        for j in 0..ELECTRON_NUM {
            let (a, b) = (r(i), r(j));
            let want =
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            assert!(
                (d.get(0, i, j) - want).abs() <= 1e-12,
                "ee[{i}][{j}] = {}, want {want}",
                d.get(0, i, j)
            );
        }
    }
}

/// `en_distance` is `[walk][e][n]`: with one walker, every entry
/// equals `|r_i - R_k|` (48 entries, tolerance 1e-12), and a
/// wrong-length buffer is rejected with `Error::Size` (spec §12.7).
#[test]
fn en_distance_layout() {
    let mut ctx = h2o();
    ctx.set_electron_coord(Layout::Aos, 1, &COORDS_A)
        .expect("set_electron_coord");
    let mut out = vec![0.0f64; ELECTRON_NUM * NUCLEUS_NUM];
    ctx.en_distance(&mut out).expect("en_distance");
    let d = EnDistance::new(&out, 1, ELECTRON_NUM, NUCLEUS_NUM).expect("EnDistance::new");
    assert_eq!(d.walk_num(), 1);
    for i in 0..ELECTRON_NUM {
        let el = [COORDS_A[3 * i], COORDS_A[3 * i + 1], COORDS_A[3 * i + 2]];
        for (k, n) in COORD.iter().enumerate() {
            let want =
                ((el[0] - n[0]).powi(2) + (el[1] - n[1]).powi(2) + (el[2] - n[2]).powi(2)).sqrt();
            assert!(
                (d.get(0, i, k) - want).abs() <= 1e-12,
                "en[{i}][{k}] = {}, want {want}",
                d.get(0, i, k)
            );
        }
    }
    // A wrong-length buffer is rejected before any FFI call.
    assert!(
        matches!(
            EnDistance::new(&[0.0; 47], 1, 8, 3),
            Err(Error::Size { .. })
        ),
        "EnDistance::new must reject a 47-element buffer (want 24)"
    );
}

/// `mo_vgl` through the [`MoVgl`] view: 23 MOs, every value finite,
/// and at least one `|value| > 0.01` (the electron sits inside the
/// basis) (spec §12.8).
#[test]
fn mo_vgl_view() {
    let mut ctx = h2o();
    ctx.set_electron_coord(Layout::Aos, 1, &COORDS_A)
        .expect("set_electron_coord");
    assert_eq!(ctx.mo_num().expect("mo_num"), MO_NUM);
    let mut out = vec![0.0f64; ELECTRON_NUM * 5 * MO_NUM];
    ctx.mo_vgl(&mut out).expect("mo_vgl");
    let v = MoVgl::new(&out, ELECTRON_NUM, MO_NUM).expect("MoVgl::new");
    assert_eq!(v.point_num(), ELECTRON_NUM);
    assert_eq!(v.mo_num(), MO_NUM);
    let mut any = false;
    for p in 0..ELECTRON_NUM {
        for mo in 0..MO_NUM {
            let x = v.value(p, mo);
            assert!(x.is_finite(), "MO value not finite at point {p}, MO {mo}");
            if x.abs() > 0.01 {
                any = true;
            }
        }
    }
    assert!(
        any,
        "no MO value above 0.01: the electron is outside the basis?"
    );
}

/// The views reject wrong-length buffers with [`Error::Size`]
/// (spec §12.9).
#[test]
fn views_reject_wrong_lengths() {
    assert!(
        matches!(MoVgl::new(&[], 8, 23), Err(Error::Size { .. })),
        "MoVgl::new must reject an empty buffer"
    );
    assert!(
        matches!(EeDistance::new(&[0.0; 10], 1, 8), Err(Error::Size { .. })),
        "EeDistance::new must reject a 10-element buffer (want 64)"
    );
    assert!(
        matches!(NucleusCoord::new(&[0.0; 8], 3), Err(Error::Size { .. })),
        "NucleusCoord::new must reject an 8-element buffer (want 9)"
    );
}

/// The public-API adjugate contract: the same 3x3 hand matrix as the
/// internal unit test — cheap duplication is the published contract
/// (spec §12.10).
#[test]
fn adjugate() {
    let ctx = h2o();
    // A (math) = [[1,2,3],[4,5,6],[7,8,10]], det = -3, column-major.
    let a = [1.0, 4.0, 7.0, 2.0, 5.0, 8.0, 3.0, 6.0, 10.0];
    let mut b = [0.0f64; 9];
    let det = ctx.adjugate(3, &a, 3, &mut b, 3).expect("adjugate");
    assert!((det + 3.0).abs() < 1e-12, "det = {det}, want -3");
    // B (math) = [[2,4,-3],[2,-11,6],[-3,6,-3]], column-major.
    let want = [2.0, 2.0, -3.0, 4.0, -11.0, 6.0, -3.0, 6.0, -3.0];
    for k in 0..9 {
        assert!(
            (b[k] - want[k]).abs() < 1e-12,
            "b[{k}] = {}, want {}",
            b[k],
            want[k]
        );
    }
}
