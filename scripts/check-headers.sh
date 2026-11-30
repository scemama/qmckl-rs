#!/usr/bin/env bash
# Compare the 24 prototypes declared in src/sys.rs with the installed
# qmckl.h (spec §15). A text check, not a parser: the goal is to catch
# an API drift, not to be clever.
#
# Header lookup: $QMCKL_DIR/include/qmckl.h, then `pkg-config
# --variable=includedir qmckl`. Exit status: 0 = all 24 prototypes
# found, 1 = a prototype is missing or changed, 2 = qmckl.h not found
# or the list below does not hold exactly 24 lines.
set -u -o pipefail

hdr=${QMCKL_DIR:+$QMCKL_DIR/include/qmckl.h}
if [ ! -f "${hdr:-/nonexistent}" ]; then
  inc=$(pkg-config --variable=includedir qmckl 2>/dev/null) || true
  hdr=${inc:-}/qmckl.h
fi
[ -f "$hdr" ] || { echo "check-headers: qmckl.h not found (set QMCKL_DIR)" >&2; exit 2; }
norm=$(perl -0777 -pe 's{/\*.*?\*/}{}gs' "$hdr" | tr -d ' \t\n')

count=0
bad=0
while IFS= read -r line; do
  [ -n "$line" ] || continue
  count=$((count + 1))
  key=$(printf '%s' "$line" | tr -d ' \t')
  case "$norm" in
    *"$key"*) ;;
    *) echo "MISSING/CHANGED: $line" >&2; bad=1 ;;
  esac
done <<'EOF'
qmckl_context qmckl_context_create();
qmckl_exit_code qmckl_context_destroy(const qmckl_context context);
qmckl_exit_code qmckl_context_set_num_threads(const qmckl_context context, const int32_t num_threads);
qmckl_exit_code qmckl_context_get_num_threads(const qmckl_context context, int32_t* const num_threads);
qmckl_exit_code qmckl_trexio_read(const qmckl_context context, const char* file_name, const int64_t size_max);
qmckl_exit_code qmckl_get_error(qmckl_context context, qmckl_exit_code *exit_code, char* function_name, char* message);
const char* qmckl_string_of_error(const qmckl_exit_code error);
qmckl_exit_code qmckl_get_electron_num(const qmckl_context context, int64_t* const num);
qmckl_exit_code qmckl_get_electron_up_num(const qmckl_context context, int64_t* const up_num);
qmckl_exit_code qmckl_get_electron_down_num(const qmckl_context context, int64_t* const down_num);
qmckl_exit_code qmckl_get_electron_walk_num(const qmckl_context context, int64_t* const walk_num);
qmckl_exit_code qmckl_set_electron_coord(qmckl_context context, const char transp, const int64_t walk_num, const double* coord, const int64_t size_max);
qmckl_exit_code qmckl_get_electron_coord(const qmckl_context context, const char transp, double* const coord, const int64_t size_max);
qmckl_exit_code qmckl_get_electron_ee_distance(qmckl_context context, double* const distance, const int64_t size_max);
qmckl_exit_code qmckl_get_electron_en_distance(qmckl_context context, double* const distance, const int64_t size_max);
qmckl_exit_code qmckl_get_nucleus_num(const qmckl_context context, int64_t* const num);
qmckl_exit_code qmckl_get_nucleus_charge(const qmckl_context context, double* const charge, const int64_t size_max);
qmckl_exit_code qmckl_get_nucleus_coord(const qmckl_context context, const char transp, double* const coord, const int64_t size_max);
qmckl_exit_code qmckl_get_nucleus_repulsion(qmckl_context context, double* const energy);
qmckl_exit_code qmckl_get_nucleus_nn_distance(qmckl_context context, double* distance, const int64_t size_max);
qmckl_exit_code qmckl_get_mo_basis_mo_num(const qmckl_context context, int64_t* mo_num);
qmckl_exit_code qmckl_get_mo_basis_mo_vgl(qmckl_context context, double* const mo_vgl, const int64_t size_max);
qmckl_exit_code qmckl_get_mo_basis_mo_value(qmckl_context context, double* const mo_value, const int64_t size_max);
qmckl_exit_code qmckl_adjugate(const qmckl_context context, const int64_t n, const double* A, const int64_t lda, double* const B, const int64_t ldb, double* det_l);
EOF

if [ "$count" -ne 24 ]; then
  echo "check-headers: expected 24 prototypes in the list, found $count" >&2
  exit 2
fi
if [ "$bad" -ne 0 ]; then
  echo "check-headers: API drift detected against $hdr" >&2
  exit 1
fi
echo "check-headers: 24 prototypes OK against $hdr"
