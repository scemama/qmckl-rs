# qmckl-rs

Safe Rust binding for the [QMCkl](https://trex-coe.github.io/qmckl)
quantum Monte Carlo kernel library.

v0.1 wraps the small subset QMC=Chem 3 needs: context management,
TREXIO input, electrons and nuclei (counts, charges, coordinates,
repulsion energy, nuclear distances), MO values with gradients and
Laplacians, electron–electron and electron–nucleus distances, and the
adjugate. It is **not** a mirror of the 242-function C API — the
design contract and the deferred surface are in `PLAN.md`
(§2 "What is deliberately not in v0.1").

## Requirements

- QMCkl **>= 1.2, < 2**: the `num_threads` accessors used by
  `Context::set_threads`/`threads` do not exist in the v1.1.0 release;
  QMCkl 1.2.0 is the first version that reports them. The build script
  enforces the range and `Context::version()` returns it.
- Built with TREXIO for `Context::from_trexio` (PLAN R-06).
- Found through pkg-config or the `QMCKL_DIR` environment variable
  (prefix of the QMCkl installation; `build.rs` prepends
  `$QMCKL_DIR/lib/pkgconfig`).

## Building and running

```sh
export PATH=$HOME/.cargo/bin:$PATH
export QMCKL_DIR=/path/to/qmckl/install
export PKG_CONFIG_PATH=$QMCKL_DIR/lib/pkgconfig
export LD_LIBRARY_PATH=$QMCKL_DIR/lib:/path/to/trexio/install/lib
cargo build
cargo test
cargo run --example h2o
```

Dynamic linking is the default and **no rpath is embedded** (a
published crate must not bake absolute paths), so `LD_LIBRARY_PATH`
must cover the QMCkl and TREXIO library directories at run time.

## Features

- `trexio` (default): `Context::from_trexio`.
- `static`: link `libqmckl.a` instead of the shared library
  (`QMCKL_STATIC=1` or `=true` also works).

## Usage

```rust
use qmckl::{Context, Layout, MoVgl};

let mut ctx = Context::from_trexio("h2o.h5")?;
let (e, m) = (ctx.electron_num()?, ctx.mo_num()?);
let coords = /* [walk][electron][3], 3 * walk_num * e doubles */;
ctx.set_electron_coord(Layout::Aos, walk_num, &coords)?;
let mut vgl = vec![0.0; walk_num * e * 5 * m]; // [point][5][mo]
ctx.mo_vgl(&mut vgl)?;
let vgl = MoVgl::new(&vgl, walk_num * e, m)?;
let (value, lapl) = (vgl.value(point, mo), vgl.lapl(point, mo));
let grad = [0, 1, 2].map(|axis| vgl.grad(point, mo, axis));
```

All buffers are caller-supplied and length-checked **before** the FFI
call (`Error::Size` otherwise); the typed views (`MoVgl`,
`EeDistance`, `EnDistance`, `NucleusCoord`) are zero-cost and
length-checked at construction.

## Swapping with rustqmckl

`rustqmckl` reimplements the same library in Rust. The two crates share
their data contract on purpose, so an engine can move from one to the
other without reshaping its buffers:

- walker coordinates are `[walk][electron][3]` with `Layout::Aos`
  (`Layout::Soa` is `[walk][3][electron]` in both crates; the variants
  carry the same names);
- every output buffer is the buffer of the matching C getter —
  `[point][5][mo]` for MO VGL, `[walk][e][e]`, `[walk][e][n]`, `[n][3]`,
  `[n][n]` — so a `rustqmckl` slab wraps directly:
  `MoVgl::new(outputs.get(Qty::MoVgl)?, walkers * e, m)`;
- `Error::code()`, `Error::op()` and `Error::detail()` carry the same
  names and roles as `rustqmckl::Error`, with the QMCkl exit code as the
  discriminator (the constants `QMCKL_NOT_PROVIDED` and friends are
  re-exported for the comparison).

The call shapes differ (one getter per call here, one pooled `submit`
there), and that adapter belongs to the consumer. Coverage gaps on the
`rustqmckl` side are tracked in `scemama/rustqmckl#1`.

## MSRV and licence

MSRV 1.85, edition 2021. BSD-3-Clause, like QMCkl.

## Not in 0.1

Jastrow setters/getters, the point/AO API, forces, Hessian, cusp fit,
`select_mo`, `rescale`, `context_copy`, the `qmckl_dgemm/dgemv/dger`
helpers and the legacy AO kernels — see `PLAN.md` §2 for the full list
and the versions they are scheduled for.
