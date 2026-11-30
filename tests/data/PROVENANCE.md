# Provenance: h2o.h5

- **Source**: copied from the QMC=Chem 2 test suite
  (`/home/scemama/qmcchem2/test/h2o/work/h2o.h5`).
- **Date copied**: 2026-11-30
- **Size**: 58528 bytes
- **sha256**: `3754009a8f532b7d8a4e9443fd5b5a5bb49880d6c77c6bda9d22c2f93d36870c`

## Contents

ECP water test wave function from a QMC=Chem 2 run:

- 3 nuclei: O (Z = 6 after the ECP), 2 H, at
  (0, 0, 0), (1.8088458472840969, 0, 0),
  (-0.45351009673224491, 1.751071639734189, 0);
- 8 electrons: 4 up, 4 down;
- 24 AOs from 11 shells / 59 primitives;
- 23 MOs;
- 1 determinant;
- ECP data present.

Nucleus–nucleus repulsion V_nn = 6.9836100229298017 (the Coulomb sum
over the coordinates; equals the `nucleus_repulsion` attribute of the
file, spec §0.3.2).

The file is a numerical dataset produced by a QMC=Chem 2 run and copied
from its test suite; it contains no code. It is committed once and never
regenerated (spec §19).
