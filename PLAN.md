# qmckl-rs — a Rust binding for QMCkl

Status: **in development** — v0.1 implemented (phases B0.1–B5.1), tests green
against QMCkl 1.2.0. Four facts changed while implementing and are reflected
below: the QMCkl floor is 1.2 (R-08), `qmckl_trexio_read` takes `size_max` 4095
(§1.2), the fixture's V_nn is `6.9836100229298017` (§4, B2.2), and the error
enum has no `Version` variant and `Context` no `walk_num` field (§1.1, §1.2).
This is the
first project to build: QMC=Chem 3 depends on it, and nothing in
QMC=Chem 3 should call QMCkl's C API directly.

Scope of v0.1: a **small, safe, tested** binding of the functions QMC=Chem 3
needs (context, TREXIO, nuclei, electrons, MO VGL, distances, adjugate).
Not a mirror of the 242-function C API. The full API can grow later without
changing the v0.1 surface.

## 0. Fixed decisions

| Id | Decision | Why |
|---|---|---|
| R-01 | One crate `qmckl` with a private `sys` module for v0.1. Split into `qmckl-sys` + `qmckl` only if a second consumer needs the raw layer. | YAGNI; the safe facade is the product. |
| R-02 | `sys` is hand-written for the tested subset. No bindgen at build time. A `scripts/check-headers.sh` compares the hand-written signatures with the installed `qmckl.h` (or a pinned copy) in CI. | HPC nodes often lack libclang; a build-time bindgen dependency is a deployment trap. |
| R-03 | No `unsafe` outside `sys`; `#![deny(unsafe_op_in_unsafe_fn)]`, `#![warn(missing_docs)]`. | The point of the crate is a safe boundary. |
| R-04 | `Context` is `!Send + !Sync` (raw handle) and every call that can mutate QMCkl's cache takes `&mut self`. | QMCkl contexts are not designed for concurrent use; the type system should say so. The engine uses one context per rank and shares only plain buffers with rayon. |
| R-05 | `Context::from_trexio(path)` wraps `qmckl_trexio_read`; it loads **nuclei, AO basis and MO coefficients only**. Determinants, ECP and Jastrow are the caller's job. | That is what QMCkl does; the binding must not pretend otherwise. |
| R-06 | Feature `trexio` (default on) gates `from_trexio`. It requires a QMCkl built with TREXIO; if not, the call returns a clear `Error::NotProvided`/`Error::Qmckl`. | QMCkl can be built without TREXIO; the binding still compiles. |
| R-07 | Dynamic linking by default, feature `static` for `pkg-config --static` / `QMCKL_STATIC=1`. | Most users link the shared library; static is for self-contained binaries. |
| R-08 | Supported QMCkl: `>= 1.2, < 2`. The build script reads the version from `qmckl.pc` and sets `DEP_QMCKL_VERSION`; `qmckl::version()` returns it. | The `num_threads` accessors do not exist in the v1.1.0 release; a version guard turns a runtime mystery into a build error. |
| R-09 | Licence: **BSD-3-Clause**, matching QMCkl. | It is a binding of a BSD library; GPL-3 QMC=Chem can consume it. |
| R-10 | MSRV 1.85, edition 2021. | Wide enough for HPC distros; no need for 2024. |
| R-11 | Test asset: the 58 KB `h2o.h5` from `~/qmcchem2/test/h2o/work/h2o.h5` (ECP water, 1 determinant, 23 MOs, 8 electrons), committed with provenance. | Small, real, exercises AO/MO/TREXIO. |
| R-12 | GitHub repository `scemama/qmckl-rs` initially (transfer to `trex-coe` is the user's call). Local path `~/qmckl-rs`. | Separate repo, as chosen. |
| R-13 | The v0.1 safe API, the array layouts and the error semantics are the **reference contract** for a pure-Rust `rustqmckl`. The layout tests in §3 are written to be reusable as a conformance suite. `qmckl-rs` does not depend on `rustqmckl`, and `rustqmckl` does not depend on `qmckl-rs`. | The user is prototyping a Rust QMCkl; QMC=Chem 3 will swap backends behind its own `Kernels` trait. A shared contract makes that adapter thin, without coupling the two projects. |

## 1. Public API of v0.1

The exact contract QMC=Chem 3 codes against. Anything not here is not in
v0.1.

### 1.1 Error

```rust
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("QMCkl error {code} in {function}: {message}")]
    Qmckl { code: i32, function: String, message: String },
    #[error("QMCkl returned a null context")]
    NullContext,
    #[error("{what}: expected {expected} elements, got {actual}")]
    Size { what: &'static str, expected: usize, actual: usize },
    #[error("QMCkl was built without TREXIO support")]
    NoTrexio,
    #[error("{0}")]
    Io(#[from] std::io::Error),
}
```

`Error::Qmckl` is built by `Context::check(rc)`:
`qmckl_get_error(ctx, &mut code, function[256], message[1024])`.
`qmckl_get_error` returns `QMCKL_SUCCESS` and writes the stored code; if it
fails or the buffers are empty, fall back to
`qmckl_string_of_error(rc)`. Never call `qmckl_check` (it returns the
context's stale code, not its argument).

### 1.2 Context

```rust
pub struct Context {
    handle: i64,                           // qmckl_context
    _not_send_sync: PhantomData<*mut ()>,  // i64 alone would be Send + Sync
}

impl Context {
    pub fn new() -> Result<Self, Error>;
    #[cfg(feature = "trexio")]
    pub fn from_trexio(path: impl AsRef<Path>) -> Result<Self, Error>;
    pub fn version() -> &'static str;              // build-time QMCkl version
    pub fn set_threads(&mut self, n: usize) -> Result<(), Error>;
    pub fn threads(&self) -> Result<usize, Error>;
}
```

- `new` returns `Err(NullContext)` if `qmckl_context_create()` returns 0.
- `Drop` calls `qmckl_context_destroy`; a failure is logged, never panics.
- `set_threads` calls `qmckl_context_set_num_threads`; `threads` calls the
  getter. Set threads before the first `mo_vgl`.
- `from_trexio` = `new()` + `qmckl_trexio_read(ctx, path, 4095)`. A path
  that does not fit or cannot be opened is an error, not a panic.

### 1.3 System

```rust
impl Context {
    pub fn electron_num(&self) -> Result<usize, Error>;
    pub fn electron_up_num(&self) -> Result<usize, Error>;
    pub fn electron_dn_num(&self) -> Result<usize, Error>;

    pub fn nucleus_num(&self) -> Result<usize, Error>;
    pub fn nucleus_charge(&self, out: &mut [f64]) -> Result<(), Error>;
    pub fn nucleus_coord(&self, layout: Layout, out: &mut [f64]) -> Result<(), Error>;
    pub fn nucleus_repulsion(&mut self) -> Result<f64, Error>;
    pub fn nucleus_nn_distance(&mut self, out: &mut [f64]) -> Result<(), Error>; // [N][N]
}
```

`nucleus_coord(Layout::Aos, out)` uses `transp='N'`: one `(x,y,z)` triplet
per nucleus, `[N][3]`, matching the walkers layout; `Layout::Soa` gives
`[3][N]` (`transp='T'`). A unit test pins the Aos order against the TREXIO
`nucleus_coord` of the fixture and the Soa order as its transpose.

### 1.4 Electrons and MOs

```rust
impl Context {
    pub fn set_electron_coord(
        &mut self, layout: Layout, walk_num: usize, coords: &[f64],
    ) -> Result<(), Error>;
    pub fn mo_num(&self) -> Result<usize, Error>;
    pub fn mo_vgl(&mut self, out: &mut [f64]) -> Result<(), Error>;   // [point][5][mo]
    pub fn ee_distance(&mut self, out: &mut [f64]) -> Result<(), Error>; // [walk][e][e]
    pub fn en_distance(&mut self, out: &mut [f64]) -> Result<(), Error>; // [walk][e][n]
}
```

- `set_electron_coord` takes `[walk][electron][3]` with `Layout::Aos`
  (`'N'`, the walkers HDF5) or `[walk][3][electron]` with `Layout::Soa`
  (`'T'`). It checks `coords.len() == 3*walk_num*electron_num`. The first
  call also fixes `walk_num`; later calls may change it.
- `mo_vgl` returns `point_num * 5 * mo_num` doubles, with
  `point = walker*electron_num + electron`, components `(value, dx, dy, dz, lapl)`.
- `ee_distance` is `walk_num*electron_num^2`; `en_distance` is
  `walk_num*electron_num*nucleus_num`.

Typed views (zero-cost, length-checked):

```rust
pub struct MoVgl<'a> { data: &'a [f64], point_num: usize, mo_num: usize }
impl MoVgl<'_> {
    pub fn new(data: &[f64], point_num: usize, mo_num: usize) -> Result<Self, Error>;
    pub fn value(&self, point: usize, mo: usize) -> f64;
    pub fn grad(&self, point: usize, mo: usize, axis: usize) -> f64;
    pub fn lapl(&self, point: usize, mo: usize) -> f64;
}

pub struct EeDistance<'a> { /* [walk][e][e] */ }
pub struct EnDistance<'a> { /* [walk][e][n] */ }
pub struct NucleusCoord<'a> { /* [n][3] */ }
```

The engine never indexes a flat buffer by hand; it goes through these.

### 1.5 Adjugate

```rust
impl Context {
    pub fn adjugate(&self, n: usize, a: &[f64], lda: usize,
                    b: &mut [f64], ldb: usize) -> Result<f64, Error>;
}
```

Column-major, `B = det(A) * A^{-1}`. The binding checks `n > 0`, `lda >= n`,
`ldb >= n`, `a.len() >= lda*n`, `b.len() >= ldb*n`. `det == 0` means the
matrix is singular; the adjugate is then unusable and the caller must
rebuild or reject the move. The engine stores the Slater matrix
column-major, so no transpose is needed at the call site.

### 1.6 Layout, exit codes, and interchange with rustqmckl

```rust
pub enum Layout { Aos, Soa }   // 'N' = [point][3], 'T' = [3][point]
pub use {QMCKL_SUCCESS, QMCKL_FAILURE, QMCKL_INVALID_CONTEXT,
         QMCKL_INVALID_ARG_3, QMCKL_NOT_PROVIDED};           // for Error::code

impl Error {
    pub fn code(&self) -> i32;          // the QMCkl exit code, the discriminator
    pub fn op(&self) -> &str;           // the C function, or "qmckl-rs"
    pub fn detail(&self) -> Cow<'_, str>;
}
```

`Layout` and the three error accessors carry the names, variants and roles
of the `rustqmckl` facade (`Layout::{Aos, Soa}`, `Error::code/op/detail`),
so the engine spells the layout and branches on the exit code once for
either crate; the two `Layout` enums are distinct types on purpose, since
neither crate depends on the other. The binding's own pre-FFI failures
report the code a C caller would have seen (`Size` →
`QMCKL_INVALID_ARG_3`, `NullContext` → `QMCKL_INVALID_CONTEXT`,
`NoTrexio`/`Io` → `QMCKL_FAILURE`).

The data contract is the same in both crates, which is what makes the swap
a coverage question rather than a conversion one: walker coordinates are
`[walk][e][3]` with `Layout::Aos`, and every output buffer is the buffer
of the matching C getter (`[point][5][mo]`, `[walk][e][e]`,
`[walk][e][n]`, `[n][3]`, `[n][n]`). A `rustqmckl` slab is therefore
wrapped by these views without a conversion:
`MoVgl::new(outputs.get(Qty::MoVgl)?, walkers * electron_num, mo_num)`.
See the parity gap in `scemama/rustqmckl#1`.

## 2. What is deliberately not in v0.1

- Jastrow setter/getters (`qmckl_set_jastrow_champ_*`,
  `qmckl_get_jastrow_champ_value/gl`) — v0.2, needed by QMC=Chem 3 Phase 12.
- Point/AO API (`qmckl_set_point`, `qmckl_get_ao_basis_ao_vgl`) — v0.2,
  needed by the non-local ECP grid (QMC=Chem 3 Phase 5).
- Forces, Hessian, cusp fit, `select_mo`, `rescale`, `context_copy`,
  `qmckl_dgemm/dgemv/dger`, the legacy AO kernels — not needed by
  QMC=Chem 3; add only with a consumer and a test.
- The Fortran interface (`qmckl_f.F90`) — irrelevant to Rust.
- A `qmckl-sys` crate — the private `sys` module is enough until a second
  consumer appears.

## 3. Layout invariants and the tests that pin them

Every trap the C API leaves to the caller gets a unit test:

| Invariant | Test |
|---|---|
| `set_electron_coord` is `[walk][e][3]`, `'N'` | set 2 walkers, `get_electron_coord` (internal test only) round-trips |
| `Layout::Soa` is `[walk][3][e]` | the same two walkers in AoS and in SoA give bit-identical `mo_vgl` |
| `mo_vgl` is `[point][5][mo]`, `(v,dx,dy,dz,lapl)` | finite differences of `mo_value` (call `qmckl_get_mo_basis_mo_value` in the test) |
| `point = walker*e + electron` | two walkers, same electron, compare with two single-walker calls |
| `ee_distance` is `[walk][e][e]` | hand distances on the fixture geometry |
| `en_distance` is `[walk][e][n]` | hand distances |
| `nucleus_coord('N')` is `[n][3]`, `'T'` is `[3][n]` | compare with the TREXIO `nucleus_coord`, and SoA against the AoS transpose |
| `adjugate` is column-major and `B=det*A^{-1}` | 3×3 hand matrix, compare `B` and `det` |
| `qmckl_get_error` buffers are 256/1024 | force an error, check `function`/`message` are non-empty |
| `Error::code/op/detail` | a `NOT_PROVIDED` failure and a `Size` failure report the C code, the entry point, the text |
| `Context` is `!Send + !Sync` | `static_assertions::assert_not_impl_any!(Context: Send, Sync)` |

The finite-difference test is the important one: it pins the MO VGL layout
without trusting a hard-coded reference.

## 4. Phases

| Phase | Deliverable | Gate |
|---|---|---|
| B0.1 | `cargo init --lib`, `README.md`, `LICENSE` (BSD-3), `.gitignore`, CI skeleton | `cargo build` |
| B0.2 | `build.rs`: pkg-config `qmckl`, `QMCKL_DIR` fallback, version check, `static` feature, `cargo:rustc-check-cfg` | `cargo build` against the dell install |
| B0.3 | `src/sys.rs`: exact `extern "C"` declarations for the v0.1 subset, opaque `qmckl_context = i64` | link test |
| B1.1 | `Error` + `Context::check`, `Context::new/Drop`, `version` | create/destroy, error path |
| B1.2 | `set_threads`/`threads` | `set_threads(2)` then `threads()==2` |
| B2.1 | `from_trexio` (feature `trexio`) | counts on `h2o.h5` |
| B2.2 | `nucleus_num/charge/coord/repulsion/nn_distance` | V_nn `6.9836100229298017` on `h2o.h5` |
| B3.1 | `set_electron_coord`, `mo_num`, `mo_vgl` + `MoVgl` view | finite-difference MO VGL |
| B3.2 | `ee_distance`/`en_distance` + views | hand distances |
| B4.1 | `adjugate` | 3×3 hand matrix |
| B5.1 | docs (`#![warn(missing_docs)]`), examples in `examples/` | `cargo doc` clean |
| B5.2 | release 0.1.0; QMC=Chem 3 P0.2 consumes it | `cargo test` in QMC=Chem 3 |
| B6 | Jastrow (0.2) | value/gl vs finite differences |
| B7 | Point/AO (0.2) | AO VGL at a point vs an electron evaluation |

The first release is B5.2. Everything before it is on QMC=Chem 3's critical
path; B6/B7 can be done in parallel with QMC=Chem 3 Phases 2–4.

## 5. CI

- Ubuntu latest, `gcc`, `gfortran`, `autotools`, `libhdf5-dev`, `libopenblas-dev`.
- Build TREXIO 2.6 and QMCkl 1.2.0 from pinned tarballs/tags; cache
  `$HOME/.local/qmckl` by `(qmckl version, trexio version, compiler)`.
  QMCkl is configured `--with-trexio` so the `trexio` feature is tested.
- Jobs: `fmt`, `clippy -D warnings`, `test` (default features), `test
  --no-default-features` (no TREXIO), `doc`.
- `scripts/check-headers.sh`: grep the pinned `qmckl.h` for each
  hand-written prototype and fail if a signature changed. It is a text
  check, not a parser: the goal is to catch an API drift, not to be clever.
- No bindgen, no libclang.

## 6. Consumption by QMC=Chem 3

```toml
# qmcchem3/Cargo.toml
qmckl = { path = "../qmckl-rs", version = "0.1" }
```

During development, a path dependency. After the first release, a git tag
or crates.io version. QMC=Chem 3's `build.rs` no longer links QMCkl; it
only links TREXIO (through the `trexio` crate) and HDF5. The `QMCKL_DIR`
environment variable is read by `qmckl-rs`'s build script, not by QMC=Chem 3.

The `qmckl` crate does not know about walkers, determinants, ECP, blocks or
QMC=Chem. It exposes QMCkl, nothing else. QMC=Chem 3 wraps it in its
`Kernels` trait (`src/kernels/c.rs`), so no `qmckl::` type reaches the
physics modules.

## 7. Relationship to rustqmckl (separate project)

`scemama/rustqmckl` is a pure-Rust re-implementation of QMCkl, evaluated in
parallel. If it is faster, QMC=Chem 3 will switch to it behind its own
`Kernels` trait (QMC=Chem 3 D-16); `qmckl-rs` remains the C binding for
other consumers.

To keep that swap cheap:

- `rustqmckl` should mirror the v0.1 API in §1: same method names, same
  array layouts, same `Result<_, Error>` semantics, same `[walk][e][3]`,
  `[point][5][mo]`, `[walk][e][e]`, `[walk][e][n]` and column-major
  adjugate conventions.
- The §3 layout tests are the conformance suite. Run them against
  `rustqmckl` unchanged (or with a thin test adapter) before claiming a
  drop-in replacement.
- The two projects do not depend on each other. If a shared conformance
  crate ever earns its keep, extract it then; do not create it now.
- A backend swap is accepted only if the QMC=Chem 3 oracle gates pass and
  a cross-backend equivalence test agrees (QMC=Chem 3 P13.2/P13.3). Speed
  alone is not enough.

## 8. Open questions

| Id | Question | Default |
|---|---|---|
| RQ-1 | GitHub owner/name: `scemama/qmckl-rs` now, `trex-coe/qmckl-rs` later? | `scemama/qmckl-rs` |
| RQ-2 | One crate or `qmckl-sys` + `qmckl` from day one? | one crate, split later |
| RQ-3 | Publish 0.1.0 to crates.io, or keep it a git/path dependency until QMC=Chem 3 stabilises? | path/git first, publish at 0.2 |
| RQ-4 | Who owns the QMCkl version pin when QMCkl releases 1.2? | the binding's CI, with a 0.x minor bump |
