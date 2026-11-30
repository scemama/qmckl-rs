//! Raw QMCkl C API for the v0.1 subset.
//!
//! This module is the only place in the crate allowed to contain `unsafe`
//! code: the crate root carries `#![deny(unsafe_code)]` and the
//! `#![allow(unsafe_code)]` at the top of this file is what makes the
//! confinement machine-checked (spec §0.4). It holds
//!
//! - the C types (`qmckl_context`, `qmckl_exit_code`) and the exit-code
//!   constants;
//! - the `extern "C"` declarations, the 24 prototypes of the v0.1 subset
//!   verbatim from QMCkl 1.2.0's `qmckl.h` (whitespace-insensitive;
//!   `scripts/check-headers.sh` compares them in CI). `qmckl_trexio_read`
//!   follows the `trexio` feature, and two more (`get_electron_coord`,
//!   `get_mo_basis_mo_value`) are `cfg(all(test, feature = "trexio"))`:
//!   their only callers are the crate's fixture-based unit tests. The
//!   attributes keep the crate `dead_code`-clean when the feature is off;
//! - one thin *safe* wrapper per declaration: slices in, exit code out, so
//!   every raw pointer lives inside a wrapper in this file.

#![allow(unsafe_code)]

use core::ffi::{c_char, CStr};

/// Opaque QMCkl context handle (`int64_t` in the C header): the address of
/// a private structure, `0` designates no context.
#[allow(non_camel_case_types)] // C API type names, kept verbatim.
pub type qmckl_context = i64;

/// QMCkl exit code (`int32_t`); see the `QMCKL_*` defines in `qmckl.h`.
#[allow(non_camel_case_types)] // C API type name, kept verbatim.
pub type qmckl_exit_code = i32;

/// `QMCKL_NULL_CONTEXT`: no context.
pub const QMCKL_NULL_CONTEXT: qmckl_context = 0;

/// `QMCKL_SUCCESS`.
pub const QMCKL_SUCCESS: qmckl_exit_code = 0;

/// `QMCKL_NOT_PROVIDED`: the input has not been set in the context.
pub const QMCKL_NOT_PROVIDED: qmckl_exit_code = 106;

/// `QMCKL_FAILURE`: a failure that no more specific code covers.
pub const QMCKL_FAILURE: qmckl_exit_code = 101;

/// `QMCKL_INVALID_CONTEXT`: the context argument is not a live context.
pub const QMCKL_INVALID_CONTEXT: qmckl_exit_code = 103;

/// `QMCKL_INVALID_ARG_3`: the third argument (1-based, context first) is
/// invalid; for the getters that is the output buffer, its `size_max`.
pub const QMCKL_INVALID_ARG_3: qmckl_exit_code = 3;

/// `QMCKL_MAX_FUN_LEN`, from QMCkl's private `qmckl_error_private_type.h`.
pub const QMCKL_MAX_FUN_LEN: usize = 256;

/// `QMCKL_MAX_MSG_LEN`, same header.
pub const QMCKL_MAX_MSG_LEN: usize = 1024;

// The 24 declarations below are the v0.1 subset, verbatim from QMCkl
// 1.2.0's qmckl.h (whitespace-insensitive); scripts/check-headers.sh
// compares this exact text (spec §15).
extern "C" {
    fn qmckl_context_create() -> qmckl_context;

    fn qmckl_context_destroy(context: qmckl_context) -> qmckl_exit_code;

    fn qmckl_context_set_num_threads(context: qmckl_context, num_threads: i32) -> qmckl_exit_code;

    fn qmckl_context_get_num_threads(
        context: qmckl_context,
        num_threads: *mut i32,
    ) -> qmckl_exit_code;

    #[cfg(feature = "trexio")]
    // Only `Context::from_trexio` calls this, so it follows the feature
    // rather than being declared unconditionally (dead_code clean under
    // `--no-default-features`).
    fn qmckl_trexio_read(
        context: qmckl_context,
        file_name: *const c_char,
        size_max: i64,
    ) -> qmckl_exit_code;

    fn qmckl_get_error(
        context: qmckl_context,
        exit_code: *mut qmckl_exit_code,
        function_name: *mut c_char,
        message: *mut c_char,
    ) -> qmckl_exit_code;

    fn qmckl_string_of_error(error: qmckl_exit_code) -> *const c_char;

    fn qmckl_get_electron_num(context: qmckl_context, num: *mut i64) -> qmckl_exit_code;

    fn qmckl_get_electron_up_num(context: qmckl_context, up_num: *mut i64) -> qmckl_exit_code;

    fn qmckl_get_electron_down_num(context: qmckl_context, down_num: *mut i64) -> qmckl_exit_code;

    fn qmckl_get_electron_walk_num(context: qmckl_context, walk_num: *mut i64) -> qmckl_exit_code;

    fn qmckl_set_electron_coord(
        context: qmckl_context,
        transp: c_char,
        walk_num: i64,
        coord: *const f64,
        size_max: i64,
    ) -> qmckl_exit_code;

    // Test-only: no production caller; the round-trip pin (unit test 5)
    // reads the coordinates back.
    #[cfg(all(test, feature = "trexio"))]
    fn qmckl_get_electron_coord(
        context: qmckl_context,
        transp: c_char,
        coord: *mut f64,
        size_max: i64,
    ) -> qmckl_exit_code;

    fn qmckl_get_electron_ee_distance(
        context: qmckl_context,
        distance: *mut f64,
        size_max: i64,
    ) -> qmckl_exit_code;

    fn qmckl_get_electron_en_distance(
        context: qmckl_context,
        distance: *mut f64,
        size_max: i64,
    ) -> qmckl_exit_code;

    fn qmckl_get_nucleus_num(context: qmckl_context, num: *mut i64) -> qmckl_exit_code;

    fn qmckl_get_nucleus_charge(
        context: qmckl_context,
        charge: *mut f64,
        size_max: i64,
    ) -> qmckl_exit_code;

    fn qmckl_get_nucleus_coord(
        context: qmckl_context,
        transp: c_char,
        coord: *mut f64,
        size_max: i64,
    ) -> qmckl_exit_code;

    fn qmckl_get_nucleus_repulsion(context: qmckl_context, energy: *mut f64) -> qmckl_exit_code;

    fn qmckl_get_nucleus_nn_distance(
        context: qmckl_context,
        distance: *mut f64,
        size_max: i64,
    ) -> qmckl_exit_code;

    fn qmckl_get_mo_basis_mo_num(context: qmckl_context, mo_num: *mut i64) -> qmckl_exit_code;

    fn qmckl_get_mo_basis_mo_vgl(
        context: qmckl_context,
        mo_vgl: *mut f64,
        size_max: i64,
    ) -> qmckl_exit_code;

    // Test-only: no production caller; the layout pins (unit tests 7
    // and 8) evaluate MO values against `mo_vgl` and finite
    // differences.
    #[cfg(all(test, feature = "trexio"))]
    fn qmckl_get_mo_basis_mo_value(
        context: qmckl_context,
        mo_value: *mut f64,
        size_max: i64,
    ) -> qmckl_exit_code;

    fn qmckl_adjugate(
        context: qmckl_context,
        n: i64,
        a: *const f64,
        lda: i64,
        b: *mut f64,
        ldb: i64,
        det_l: *mut f64,
    ) -> qmckl_exit_code;
}

/// `qmckl_context_create`: a fresh context handle, or
/// [`QMCKL_NULL_CONTEXT`] when an allocation fails.
pub(crate) fn context_create() -> qmckl_context {
    // SAFETY: no memory is exchanged; QMCkl returns a handle or 0.
    unsafe { qmckl_context_create() }
}

/// `qmckl_context_destroy`. Invariant: `ctx` is a live handle owned by
/// exactly one `Context`; Rust's `Drop` runs once per value and nulls the
/// handle right after this call, so no handle is destroyed twice.
pub(crate) fn context_destroy(ctx: qmckl_context) -> qmckl_exit_code {
    // SAFETY: ctx is a valid, still-owned handle (invariant above).
    unsafe { qmckl_context_destroy(ctx) }
}

/// `qmckl_context_set_num_threads`: set the OpenMP thread count.
pub(crate) fn context_set_num_threads(ctx: qmckl_context, n: i32) -> qmckl_exit_code {
    // SAFETY: pass-by-value arguments on a live handle.
    unsafe { qmckl_context_set_num_threads(ctx, n) }
}

/// `qmckl_context_get_num_threads`: read the OpenMP thread count.
pub(crate) fn context_get_num_threads(ctx: qmckl_context, n: &mut i32) -> qmckl_exit_code {
    // SAFETY: n is a single i32 cell we exclusively own; QMCkl writes at
    // most one value into it.
    unsafe { qmckl_context_get_num_threads(ctx, n as *mut i32) }
}

/// `qmckl_trexio_read`. QMCkl copies at most `size_max` characters of
/// the file name and then writes a NUL at index `size_max` of its
/// 4096-byte buffer, rejecting `size_max >= 4096` — the largest legal
/// value is therefore 4095 (qmckl_trexio.c, QMCkl 1.2.0).
#[cfg(feature = "trexio")]
pub(crate) fn trexio_read(ctx: qmckl_context, path: &CStr) -> qmckl_exit_code {
    // SAFETY: path is NUL-terminated and valid for the duration of the
    // call; 4095 is the largest size_max QMCkl accepts.
    unsafe { qmckl_trexio_read(ctx, path.as_ptr(), 4095) }
}

/// `qmckl_get_error`: read the context's stored error record into
/// `code`, `function` (256 bytes) and `message` (1024 bytes).
pub(crate) fn get_error(
    ctx: qmckl_context,
    code: &mut qmckl_exit_code,
    function: &mut [u8; QMCKL_MAX_FUN_LEN],
    message: &mut [u8; QMCKL_MAX_MSG_LEN],
) -> qmckl_exit_code {
    // SAFETY: the buffers have exactly QMCkl's 256/1024 sizes and are
    // exclusively borrowed; QMCkl writes one code and two NUL-terminated
    // strings, truncated to fit.
    unsafe {
        qmckl_get_error(
            ctx,
            code as *mut qmckl_exit_code,
            function.as_mut_ptr().cast::<c_char>(),
            message.as_mut_ptr().cast::<c_char>(),
        )
    }
}

/// `qmckl_string_of_error` as a `String`. Never panics: a null pointer
/// (unknown code) yields `"unknown error {code}"`.
pub(crate) fn string_of_error(code: qmckl_exit_code) -> String {
    // SAFETY: no memory is passed in; the result is either null or a
    // NUL-terminated static string, checked below before dereferencing.
    let ptr = unsafe { qmckl_string_of_error(code) };
    if ptr.is_null() {
        return format!("unknown error {code}");
    }
    // SAFETY: the null case was handled above.
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

/// `qmckl_get_electron_num`: number of electrons.
pub(crate) fn get_electron_num(ctx: qmckl_context, n: &mut i64) -> qmckl_exit_code {
    // SAFETY: n is a single i64 cell we exclusively own; QMCkl writes at
    // most one value into it.
    unsafe { qmckl_get_electron_num(ctx, n as *mut i64) }
}

/// `qmckl_get_electron_up_num`: number of spin-up electrons.
pub(crate) fn get_electron_up_num(ctx: qmckl_context, n: &mut i64) -> qmckl_exit_code {
    // SAFETY: single i64 cell, exclusive borrow; at most one write.
    unsafe { qmckl_get_electron_up_num(ctx, n as *mut i64) }
}

/// `qmckl_get_electron_down_num`: number of spin-down electrons.
pub(crate) fn get_electron_down_num(ctx: qmckl_context, n: &mut i64) -> qmckl_exit_code {
    // SAFETY: single i64 cell, exclusive borrow; at most one write.
    unsafe { qmckl_get_electron_down_num(ctx, n as *mut i64) }
}

/// `qmckl_get_electron_walk_num`: number of walkers currently set.
pub(crate) fn get_electron_walk_num(ctx: qmckl_context, n: &mut i64) -> qmckl_exit_code {
    // SAFETY: single i64 cell, exclusive borrow; at most one write.
    unsafe { qmckl_get_electron_walk_num(ctx, n as *mut i64) }
}

/// `qmckl_set_electron_coord`: set `walk_num` walkers of `3 * electron_num`
/// coordinates; `transp` is `b'N'` (`[walk][electron][3]`) or `b'T'`.
pub(crate) fn set_electron_coord(
    ctx: qmckl_context,
    transp: c_char,
    walk_num: i64,
    coord: &[f64],
) -> qmckl_exit_code {
    // SAFETY: coord is a valid slice; QMCkl reads at most
    // walk_num * electron_num * 3 doubles, bounded by size_max.
    unsafe { qmckl_set_electron_coord(ctx, transp, walk_num, coord.as_ptr(), coord.len() as i64) }
}

/// `qmckl_get_electron_coord`: read back the walker coordinates.
/// Test-only: the only caller is the round-trip pin (unit test 5).
#[cfg(all(test, feature = "trexio"))]
pub(crate) fn get_electron_coord(
    ctx: qmckl_context,
    transp: c_char,
    coord: &mut [f64],
) -> qmckl_exit_code {
    // SAFETY: unique mutable slice; QMCkl writes at most
    // size_max = coord.len() doubles.
    unsafe { qmckl_get_electron_coord(ctx, transp, coord.as_mut_ptr(), coord.len() as i64) }
}

/// `qmckl_get_electron_ee_distance`: electron–electron distances.
pub(crate) fn get_electron_ee_distance(ctx: qmckl_context, d: &mut [f64]) -> qmckl_exit_code {
    // SAFETY: unique mutable slice; at most size_max = d.len() writes.
    unsafe { qmckl_get_electron_ee_distance(ctx, d.as_mut_ptr(), d.len() as i64) }
}

/// `qmckl_get_electron_en_distance`: electron–nucleus distances.
pub(crate) fn get_electron_en_distance(ctx: qmckl_context, d: &mut [f64]) -> qmckl_exit_code {
    // SAFETY: unique mutable slice; at most size_max = d.len() writes.
    unsafe { qmckl_get_electron_en_distance(ctx, d.as_mut_ptr(), d.len() as i64) }
}

/// `qmckl_get_nucleus_num`: number of nuclei.
pub(crate) fn get_nucleus_num(ctx: qmckl_context, n: &mut i64) -> qmckl_exit_code {
    // SAFETY: single i64 cell, exclusive borrow; at most one write.
    unsafe { qmckl_get_nucleus_num(ctx, n as *mut i64) }
}

/// `qmckl_get_nucleus_charge`: nuclear charges, one per nucleus.
pub(crate) fn get_nucleus_charge(ctx: qmckl_context, q: &mut [f64]) -> qmckl_exit_code {
    // SAFETY: unique mutable slice; at most size_max = q.len() writes.
    unsafe { qmckl_get_nucleus_charge(ctx, q.as_mut_ptr(), q.len() as i64) }
}

/// `qmckl_get_nucleus_coord`: nuclear coordinates; `transp` is `b'N'`
/// (`[n][3]`) or `b'T'`.
pub(crate) fn get_nucleus_coord(
    ctx: qmckl_context,
    transp: c_char,
    c: &mut [f64],
) -> qmckl_exit_code {
    // SAFETY: unique mutable slice; at most size_max = c.len() writes.
    unsafe { qmckl_get_nucleus_coord(ctx, transp, c.as_mut_ptr(), c.len() as i64) }
}

/// `qmckl_get_nucleus_repulsion`: nucleus–nucleus repulsion energy.
pub(crate) fn get_nucleus_repulsion(ctx: qmckl_context, e: &mut f64) -> qmckl_exit_code {
    // SAFETY: a single f64 cell we exclusively own; at most one write.
    unsafe { qmckl_get_nucleus_repulsion(ctx, e as *mut f64) }
}

/// `qmckl_get_nucleus_nn_distance`: the `[n][n]` nuclear distance matrix.
pub(crate) fn get_nucleus_nn_distance(ctx: qmckl_context, d: &mut [f64]) -> qmckl_exit_code {
    // SAFETY: unique mutable slice; at most size_max = d.len() writes.
    unsafe { qmckl_get_nucleus_nn_distance(ctx, d.as_mut_ptr(), d.len() as i64) }
}

/// `qmckl_get_mo_basis_mo_num`: number of molecular orbitals.
pub(crate) fn get_mo_basis_mo_num(ctx: qmckl_context, n: &mut i64) -> qmckl_exit_code {
    // SAFETY: single i64 cell, exclusive borrow; at most one write.
    unsafe { qmckl_get_mo_basis_mo_num(ctx, n as *mut i64) }
}

/// `qmckl_get_mo_basis_mo_vgl`: MO values, gradients, Laplacians
/// (`[point][5][mo]`).
pub(crate) fn get_mo_basis_mo_vgl(ctx: qmckl_context, v: &mut [f64]) -> qmckl_exit_code {
    // SAFETY: unique mutable slice; at most size_max = v.len() writes.
    unsafe { qmckl_get_mo_basis_mo_vgl(ctx, v.as_mut_ptr(), v.len() as i64) }
}

/// `qmckl_get_mo_basis_mo_value`: MO values only (`[point][mo]`).
/// Test-only: the only callers are the layout pins (unit tests 7, 8).
#[cfg(all(test, feature = "trexio"))]
pub(crate) fn get_mo_basis_mo_value(ctx: qmckl_context, v: &mut [f64]) -> qmckl_exit_code {
    // SAFETY: unique mutable slice; at most size_max = v.len() writes.
    unsafe { qmckl_get_mo_basis_mo_value(ctx, v.as_mut_ptr(), v.len() as i64) }
}

/// `qmckl_adjugate`: column-major `B = det(A) * A^{-1}` plus the
/// determinant. QMCkl performs **no** argument check at all for `n <= 5`,
/// so the size checks in the facade are the only guard.
pub(crate) fn adjugate(
    ctx: qmckl_context,
    n: i64,
    a: &[f64],
    lda: i64,
    b: &mut [f64],
    ldb: i64,
    det: &mut f64,
) -> qmckl_exit_code {
    // SAFETY: a and b hold at least lda*n and ldb*n doubles, checked by
    // the facade before this call; det is a single f64 cell.
    unsafe {
        qmckl_adjugate(
            ctx,
            n,
            a.as_ptr(),
            lda,
            b.as_mut_ptr(),
            ldb,
            det as *mut f64,
        )
    }
}
