//! Internal unit tests: spec §11 items 1–10. They may call
//! `crate::sys` directly; the public API is pinned by the integration
//! test `tests/h2o.rs`.

#[cfg(feature = "trexio")]
use std::ffi::c_char;
use std::ffi::CStr;

use crate::error::Error;
#[cfg(feature = "trexio")]
use crate::layout::Layout;
use crate::sys;
use crate::Context;
#[cfg(feature = "trexio")]
use crate::MoVgl;

/// 8 crafted electron coordinates in `[electron][3]` order (spec
/// §12): all x, y, z distinct so that any transpose or permutation
/// changes a value. `COORDS_B` is `COORDS_A` shifted by +0.3 in x.
#[cfg(feature = "trexio")]
const COORDS_A: [f64; 24] = [
    0.1, 0.2, 0.3, 1.1, -0.4, 0.7, -0.9, 0.8, -1.3, 0.4, 1.6, 0.2, 2.1, 0.1, -0.8, -1.6, -1.1, 0.5,
    0.7, 0.3, 2.2, -0.2, -0.5, -2.4,
];
#[cfg(feature = "trexio")]
const COORDS_B: [f64; 24] = [
    0.4, 0.2, 0.3, 1.4, -0.4, 0.7, -0.6, 0.8, -1.3, 0.7, 1.6, 0.2, 2.4, 0.1, -0.8, -1.3, -1.1, 0.5,
    1.0, 0.3, 2.2, 0.1, -0.5, -2.1,
];

/// `Context` is `!Send + !Sync`: one context per thread, plain buffers
/// shared (PLAN R-04, spec §11.1).
#[test]
fn context_is_not_send_sync() {
    static_assertions::assert_not_impl_any!(Context: Send, Sync);
}

/// The build-time version is inside the supported range: the floor is
/// 1.2, not 1.1 (spec §0.3.1, §11.2).
#[test]
fn version_is_in_range() {
    let version = Context::version();
    let mut parts = version.split('.');
    let major = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or_else(|| panic!("bad version string {version:?}"));
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or_else(|| panic!("bad version string {version:?}"));
    assert_eq!(major, 1, "major version of {version:?}");
    assert!(minor >= 2, "minor version of {version:?}");
}

/// A failed QMCkl call must come back with the context's error record:
/// `qmckl_get_error` fills the 256/1024 buffers with the C function name
/// and a non-empty message (PLAN §3, spec §11.3).
#[test]
fn error_buffers_are_filled() {
    let ctx = Context::new().expect("context creation failed");

    // Facade path. Spec §11.3 asserts function.contains("nucleus_charge"),
    // but under the spec's own §7 rule ("every out length check happens
    // before the FFI call") the first QMCkl call on an empty context is
    // `qmckl_get_nucleus_num`, and *its* record (code 106, "nucleus data
    // is not provided") is what `qmckl_get_error` returns. The charge-side
    // record — the one that carries "nucleus_charge" — is pinned directly
    // through `sys` below.
    let err = ctx.nucleus_charge(&mut [0.0; 3]).unwrap_err();
    match &err {
        Error::Qmckl {
            code,
            function,
            message,
        } => {
            assert_eq!(
                *code, 106,
                "expected QMCKL_NOT_PROVIDED; got {code} in {function}: {message}"
            );
            assert!(
                function.contains("nucleus"),
                "unexpected function name {function:?}"
            );
            assert!(!message.is_empty(), "error message was empty");
        }
        other => panic!("expected Error::Qmckl, got {other:?}"),
    }

    // Direct sys path: the record stored by qmckl_get_nucleus_charge.
    let mut code: i32 = 0;
    let mut function = [0u8; sys::QMCKL_MAX_FUN_LEN];
    let mut message = [0u8; sys::QMCKL_MAX_MSG_LEN];
    sys::get_nucleus_charge(ctx.handle(), &mut [0.0; 3]);
    assert_eq!(
        sys::get_error(ctx.handle(), &mut code, &mut function, &mut message),
        sys::QMCKL_SUCCESS
    );
    assert_eq!(code, 106);
    let function = cstr(&function);
    assert!(
        function.contains("nucleus_charge"),
        "unexpected function name {function:?}"
    );
    assert!(!cstr(&message).is_empty(), "error message was empty");
}

/// The structured error read (`code`/`op`/`detail`), the shape the
/// `rustqmckl` facade uses: the ABI code is the discriminator, `op` names
/// the entry point (or the crate, for a pre-FFI check), `detail` carries
/// the text.
#[test]
fn error_accessors() {
    // A QMCkl failure: the recorded code, the C function, a non-empty
    // message.
    let ctx = Context::new().expect("context creation failed");
    let err = ctx.nucleus_charge(&mut [0.0; 3]).unwrap_err();
    assert_eq!(err.code(), sys::QMCKL_NOT_PROVIDED, "{err}");
    assert!(
        err.op().starts_with("qmckl_"),
        "op should name a QMCkl entry point, got {:?}",
        err.op()
    );
    assert!(!err.detail().is_empty(), "detail was empty");

    // The binding's own pre-FFI check: the code a C caller would have
    // seen from the getter, and the crate itself as `op`.
    let err = Error::Size {
        what: "mo_vgl",
        expected: 5,
        actual: 0,
    };
    assert_eq!(err.code(), sys::QMCKL_INVALID_ARG_3);
    assert_eq!(err.op(), "qmckl-rs");
    assert_eq!(err.detail().to_string(), err.to_string());
    assert!(err.detail().contains("expected 5"));
}

/// Wrong buffer sizes are rejected before the FFI call, with
/// [`Error::Size`] naming the quantity (spec §7, §11.4).
#[test]
fn size_errors() {
    #[cfg(feature = "trexio")]
    {
        let ctx = h2o();
        let err = ctx.nucleus_charge(&mut [0.0; 2]).unwrap_err();
        match err {
            Error::Size {
                what,
                expected,
                actual,
            } => {
                assert_eq!(what, "nucleus_charge");
                assert_eq!(expected, 3);
                assert_eq!(actual, 2);
            }
            other => panic!("expected Error::Size, got {other:?}"),
        }
    }

    // Unit test 4 (spec §11.4, phase B1): `mo_vgl` with a buffer that
    // is too short. With one walker set the expected length is
    // 8 * 5 * 23, so the empty buffer must be rejected before the FFI
    // call.
    #[cfg(feature = "trexio")]
    {
        let mut ctx = h2o();
        ctx.set_electron_coord(Layout::Aos, 1, &COORDS_A)
            .expect("set_electron_coord");
        match ctx.mo_vgl(&mut []).unwrap_err() {
            Error::Size {
                what,
                expected,
                actual,
            } => {
                assert_eq!(what, "mo_vgl");
                assert_eq!(expected, 8 * 5 * 23);
                assert_eq!(actual, 0);
            }
            other => panic!("expected Error::Size, got {other:?}"),
        }
    }

    // Unit test 4 (spec §11.4, phase B2): `adjugate` with lda < n.
    // Works on a fresh context: QMCkl performs no argument check for
    // n <= 5, so the facade's check must fire before the FFI call.
    let ctx = Context::new().expect("context creation failed");
    let a = [0.0f64; 9];
    let mut b = [0.0f64; 9];
    match ctx.adjugate(3, &a, 2, &mut b, 3).unwrap_err() {
        Error::Size {
            what,
            expected,
            actual,
        } => {
            assert_eq!(what, "adjugate:a");
            assert_eq!(expected, 3);
            assert_eq!(actual, 2);
        }
        other => panic!("expected Error::Size, got {other:?}"),
    }
}

/// A2 gate: `set_threads(2)` then `threads() == 2`.
///
/// Also pins the installed QMCkl 1.2.0 behaviour for `set_threads(0)`:
/// `QMCKL_INVALID_ARG_2` (code 2, "num_threads must be positive"). The
/// spec §18 A2 gate said "still succeeds (QMCkl does not validate)",
/// which the installed build does not do — see the implementation report.
#[test]
fn set_threads_round_trip() {
    let mut ctx = Context::new().expect("context creation failed");
    ctx.set_threads(2).expect("set_threads(2)");
    assert_eq!(ctx.threads().expect("threads()"), 2);
    match ctx.set_threads(0).unwrap_err() {
        Error::Qmckl { code, function, .. } => {
            assert_eq!(
                code, 2,
                "expected QMCKL_INVALID_ARG_2; got {code} in {function}"
            );
        }
        other => panic!("expected Error::Qmckl for set_threads(0), got {other:?}"),
    }
}

/// `set_electron_coord` is `[walk][e][3]`, `transp = 'N'`: 2 walkers
/// x 8 electrons of 48 distinct crafted doubles round-trip
/// bit-identically (PLAN §3, spec §11.5).
#[cfg(feature = "trexio")]
#[test]
fn electron_coord_round_trip() {
    let mut ctx = h2o();
    // 48 distinct doubles: a 0.125-spaced grid, perturbed by k % 7 so
    // no two coincide (spec §11.5).
    let coords: Vec<f64> = (0..48u32)
        .map(|k| (k as f64 - 24.0) * 0.125 + (k % 7) as f64 * 1e-6)
        .collect();
    ctx.set_electron_coord(Layout::Aos, 2, &coords)
        .expect("set_electron_coord");
    let mut back = vec![0.0f64; coords.len()];
    let rc = sys::get_electron_coord(ctx.handle(), b'N' as c_char, &mut back);
    assert_eq!(rc, sys::QMCKL_SUCCESS, "get_electron_coord");
    assert_eq!(back, coords, "round trip must be bit-identical");
}

/// `point = walker * electron_num + electron`: the first half of a
/// 2-walker `mo_vgl` equals the single-walker `mo_vgl` of walker 0,
/// and the second half the one of walker 1 — exact equality, same
/// kernel, same points (PLAN §3, spec §11.6).
#[cfg(feature = "trexio")]
#[test]
fn mo_vgl_point_order() {
    let mut ctx = h2o();
    let e = ctx.electron_num().expect("electron_num");
    let m = ctx.mo_num().expect("mo_num");
    let half = e * 5 * m;

    let both: Vec<f64> = COORDS_A.iter().chain(COORDS_B.iter()).copied().collect();
    ctx.set_electron_coord(Layout::Aos, 2, &both)
        .expect("set_electron_coord (2 walkers)");
    let mut vgl2 = vec![0.0f64; 2 * half];
    ctx.mo_vgl(&mut vgl2).expect("mo_vgl (2 walkers)");

    ctx.set_electron_coord(Layout::Aos, 1, &COORDS_A)
        .expect("set_electron_coord A");
    let mut vgl_a = vec![0.0f64; half];
    ctx.mo_vgl(&mut vgl_a).expect("mo_vgl A");
    assert_eq!(vgl2[..half], vgl_a, "first half must equal walker 0 alone");

    ctx.set_electron_coord(Layout::Aos, 1, &COORDS_B)
        .expect("set_electron_coord B");
    let mut vgl_b = vec![0.0f64; half];
    ctx.mo_vgl(&mut vgl_b).expect("mo_vgl B");
    assert_eq!(vgl2[half..], vgl_b, "second half must equal walker 1 alone");
}

/// The `value` component of `mo_vgl` equals a dedicated
/// `qmckl_get_mo_basis_mo_value` call, point by point and orbital by
/// orbital (spec §11.7).
#[cfg(feature = "trexio")]
#[test]
fn mo_vgl_matches_mo_value() {
    let mut ctx = h2o();
    let e = ctx.electron_num().expect("electron_num");
    let m = ctx.mo_num().expect("mo_num");
    ctx.set_electron_coord(Layout::Aos, 1, &COORDS_A)
        .expect("set_electron_coord");
    let mut vgl = vec![0.0f64; e * 5 * m];
    ctx.mo_vgl(&mut vgl).expect("mo_vgl");
    let vgl = MoVgl::new(&vgl, e, m).expect("MoVgl::new");
    let mut val = vec![0.0f64; e * m];
    let rc = sys::get_mo_basis_mo_value(ctx.handle(), &mut val);
    assert_eq!(rc, sys::QMCKL_SUCCESS, "get_mo_basis_mo_value");
    for p in 0..e {
        for mo in 0..m {
            assert_eq!(
                vgl.value(p, mo),
                val[p * m + mo],
                "value mismatch at point {p}, MO {mo}"
            );
        }
    }
}

/// The important one (spec §11.8, PLAN §3): the analytic gradient and
/// Laplacian of `mo_vgl` at point 0 (= COORDS_A[0]) agree with finite
/// differences of `qmckl_get_mo_basis_mo_value`, for every MO and
/// every axis. Central differences, `h = 1e-3`, tolerance
/// `1e-6 + 1e-4*|fd|` (gradient); 7-point sum (Laplacian), tolerance
/// `1e-3 + 1e-2*|fd|`. The max residual relative to its tolerance is
/// printed before asserting, and at least one MO must have
/// `|grad| > 0.05` so the test is not vacuous.
#[cfg(feature = "trexio")]
#[test]
fn mo_vgl_derivatives() {
    let mut ctx = h2o();
    let e = ctx.electron_num().expect("electron_num");
    let m = ctx.mo_num().expect("mo_num");
    let h = 1e-3;

    // One mo_value evaluation at `coords`: 1 walker, 8 electrons, the
    // rest of the coordinates irrelevant and fixed (spec §11.8).
    let base = mo_value(&mut ctx, e, m, &COORDS_A);
    ctx.set_electron_coord(Layout::Aos, 1, &COORDS_A)
        .expect("set_electron_coord");
    let mut vgl = vec![0.0f64; e * 5 * m];
    ctx.mo_vgl(&mut vgl).expect("mo_vgl");
    let vgl = MoVgl::new(&vgl, e, m).expect("MoVgl::new");
    let p = 0usize; // point 0 = walker 0, electron 0 = COORDS_A[0]

    // Vacuity guard: at least one MO must have |grad| > 0.05.
    let max_abs_grad = (0..m)
        .flat_map(|mo| (0..3).map(move |axis| vgl.grad(p, mo, axis).abs()))
        .fold(0.0f64, f64::max);
    assert!(
        max_abs_grad > 0.05,
        "no MO gradient above 0.05: the test would be vacuous (max {max_abs_grad})"
    );

    let mut max_abs = [0.0f64; 3];
    let mut max_rel = [0.0f64; 3];
    let mut plus: [Vec<f64>; 3] = Default::default();
    let mut minus: [Vec<f64>; 3] = Default::default();
    for axis in 0..3 {
        let mut c = COORDS_A.to_vec();
        c[axis] += h;
        plus[axis] = mo_value(&mut ctx, e, m, &c);
        let mut c = COORDS_A.to_vec();
        c[axis] -= h;
        minus[axis] = mo_value(&mut ctx, e, m, &c);
        for mo in 0..m {
            let fd = (plus[axis][mo] - minus[axis][mo]) / (2.0 * h);
            let an = vgl.grad(p, mo, axis);
            let tol = 1e-6 + 1e-4 * fd.abs();
            let res = (an - fd).abs();
            max_abs[axis] = max_abs[axis].max(res);
            max_rel[axis] = max_rel[axis].max(res / tol);
        }
    }

    // 7-point Laplacian: (sum f(p +/- h e_a) - 6 f(p)) / h^2, reusing
    // the six perturbed evaluations above.
    let mut max_lapl_abs = 0.0f64;
    let mut max_lapl_rel = 0.0f64;
    for mo in 0..m {
        let fd = (plus[0][mo] - 2.0 * base[mo] + minus[0][mo] + plus[1][mo] - 2.0 * base[mo]
            + minus[1][mo]
            + plus[2][mo]
            - 2.0 * base[mo]
            + minus[2][mo])
            / (h * h);
        let an = vgl.lapl(p, mo);
        let tol = 1e-3 + 1e-2 * fd.abs();
        let res = (an - fd).abs();
        max_lapl_abs = max_lapl_abs.max(res);
        max_lapl_rel = max_lapl_rel.max(res / tol);
    }

    eprintln!(
        "mo_vgl_derivatives: max residual vs tolerance — grad x: abs {0:.3e} rel {1:.3} | y: abs {2:.3e} rel {3:.3} | z: abs {4:.3e} rel {5:.3} | lapl: abs {6:.3e} rel {7:.3}",
        max_abs[0], max_rel[0], max_abs[1], max_rel[1], max_abs[2],
        max_rel[2], max_lapl_abs, max_lapl_rel
    );

    for axis in 0..3 {
        assert!(
            max_rel[axis] <= 1.0,
            "gradient axis {axis}: max residual {} exceeds its tolerance (relative {})",
            max_abs[axis],
            max_rel[axis]
        );
    }
    assert!(
        max_lapl_rel <= 1.0,
        "Laplacian: max residual {max_lapl_abs} exceeds its tolerance (relative {max_lapl_rel})"
    );
}

/// `adjugate` is column-major and `B = det(A) * A^{-1}`: a 3x3 hand
/// matrix, not symmetric, so a transposed layout fails. No TREXIO
/// needed — QMCkl performs no argument check for n <= 5 (spec §11.9).
#[test]
fn adjugate_3x3() {
    let ctx = Context::new().expect("context creation failed");
    // A (math) = [[1,2,3],[4,5,6],[7,8,10]], det = -3, column-major
    // storage: column i+1 is (i*3, i*3+1, i*3+2).
    let a = [1.0, 4.0, 7.0, 2.0, 5.0, 8.0, 3.0, 6.0, 10.0];
    let mut b = [0.0f64; 9];
    let det = ctx.adjugate(3, &a, 3, &mut b, 3).expect("adjugate");
    assert!((det + 3.0).abs() < 1e-12, "det = {det}, want -3");
    // B (math) = [[2,4,-3],[2,-11,6],[-3,6,-3]], column-major storage.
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

/// `adjugate` through the LAPACK path (`adjugate_general`, n > 5):
/// a 6x6 diagonal matrix, `det = 720`, `B[i][i] = 720/(i+1)`
/// (spec §11.10).
#[test]
fn adjugate_lapack_path() {
    let ctx = Context::new().expect("context creation failed");
    let n = 6usize;
    // Column-major: index j*n + i is (row i, column j).
    let a: Vec<f64> = (0..n * n)
        .map(|k| {
            let (i, j) = (k % n, k / n);
            if i == j {
                (i + 1) as f64
            } else {
                0.0
            }
        })
        .collect();
    let mut b = vec![0.0f64; n * n];
    let det = ctx.adjugate(n, &a, n, &mut b, n).expect("adjugate");
    assert!((det - 720.0).abs() < 1e-9, "det = {det}, want 720");
    for i in 0..n {
        assert!(
            (b[i * (n + 1)] - 720.0 / (i + 1) as f64).abs() < 1e-9,
            "b[{i}][{i}] = {}, want {}",
            b[i * (n + 1)],
            720.0 / (i + 1) as f64
        );
        for j in 0..n {
            if i != j {
                assert!(
                    b[j * n + i].abs() < 1e-9,
                    "b[{j}][{i}] = {}, want 0",
                    b[j * n + i]
                );
            }
        }
    }
}

/// Evaluate the MO values at the 8 electrons of one walker at
/// `coords`: `set_electron_coord(Layout::Aos, 1, coords)` +
/// `qmckl_get_mo_basis_mo_value` (spec §11.8).
#[cfg(feature = "trexio")]
fn mo_value(ctx: &mut Context, e: usize, m: usize, coords: &[f64]) -> Vec<f64> {
    ctx.set_electron_coord(Layout::Aos, 1, coords)
        .expect("set_electron_coord");
    let mut v = vec![0.0f64; e * m];
    let rc = sys::get_mo_basis_mo_value(ctx.handle(), &mut v);
    assert_eq!(rc, sys::QMCKL_SUCCESS, "get_mo_basis_mo_value");
    v
}

/// Open the committed fixture (spec §11).
#[cfg(feature = "trexio")]
fn h2o() -> Context {
    Context::from_trexio(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/h2o.h5"))
        .expect("h2o.h5 fixture failed to load")
}

/// Decode a QMCkl error buffer; the calls above guarantee it is
/// NUL-terminated and UTF-8.
fn cstr(buf: &[u8]) -> &str {
    CStr::from_bytes_until_nul(buf)
        .expect("QMCkl error buffer not NUL-terminated")
        .to_str()
        .expect("QMCkl error buffer is not UTF-8")
}
