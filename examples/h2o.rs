//! Open the committed `tests/data/h2o.h5` fixture and print the
//! system, one walker's MO values/gradients/Laplacians and the
//! smallest electron–electron distance.
//!
//! Run with: `cargo run --example h2o` (requires the `trexio`
//! feature, on by default).

use qmckl::{Context, EeDistance, Layout, MoVgl, NucleusCoord};

/// 8 crafted electron coordinates in `[electron][3]` order, the same
/// as the `COORDS_A` constant pinned by the tests.
const COORDS_A: [f64; 24] = [
    0.1, 0.2, 0.3, 1.1, -0.4, 0.7, -0.9, 0.8, -1.3, 0.4, 1.6, 0.2, 2.1, 0.1, -0.8, -1.6, -1.1, 0.5,
    0.7, 0.3, 2.2, -0.2, -0.5, -2.4,
];

fn main() -> Result<(), qmckl::Error> {
    let mut ctx = Context::from_trexio(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/h2o.h5"))?;

    println!("QMCkl version: {}", Context::version());
    println!(
        "electrons: {} (up {}, down {}), nuclei: {}, MOs: {}",
        ctx.electron_num()?,
        ctx.electron_up_num()?,
        ctx.electron_down_num()?,
        ctx.nucleus_num()?,
        ctx.mo_num()?
    );

    let n = ctx.nucleus_num()?;
    let mut charge = vec![0.0; n];
    ctx.nucleus_charge(&mut charge)?;
    println!("nuclear charges: {charge:?}");
    let mut coord = vec![0.0; 3 * n];
    ctx.nucleus_coord(Layout::Aos, &mut coord)?;
    let nc = NucleusCoord::new(&coord, n)?;
    for i in 0..nc.nucleus_num() {
        println!("nucleus {i}: {:?}", nc.coord(i));
    }
    let v_nn = ctx.nucleus_repulsion()?;
    println!("nucleus-nucleus repulsion V_nn = {v_nn} (Hartree)");

    // One walker at crafted coordinates: MO values, gradients and
    // Laplacians of MO 0..3 at electron 0 (point 0).
    let e = ctx.electron_num()?;
    let m = ctx.mo_num()?;
    ctx.set_electron_coord(Layout::Aos, 1, &COORDS_A)?;
    let mut vgl = vec![0.0; e * 5 * m];
    ctx.mo_vgl(&mut vgl)?;
    let vgl = MoVgl::new(&vgl, e, m)?;
    for mo in 0..m.min(4) {
        let grad = [0, 1, 2].map(|axis| vgl.grad(0, mo, axis));
        println!(
            "MO {mo}: value {:e}, grad ({:.4e}, {:.4e}, {:.4e}), lapl {:e}",
            vgl.value(0, mo),
            grad[0],
            grad[1],
            grad[2],
            vgl.lapl(0, mo)
        );
    }

    // Smallest electron-electron distance (off-diagonal).
    let mut ee = vec![0.0; e * e];
    ctx.ee_distance(&mut ee)?;
    let ee = EeDistance::new(&ee, 1, e)?;
    let mut min = f64::INFINITY;
    for i in 0..e {
        for j in 0..e {
            if i != j {
                min = min.min(ee.get(0, i, j));
            }
        }
    }
    println!("smallest electron-electron distance = {min}");

    Ok(())
}
