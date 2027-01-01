#!/usr/bin/env bash
# Regenerate the verbatim kernel extracts in ref/ from the legacy sources.
#
# The extracts are byte-for-byte copies of the legacy render kernel. The
# source of truth is the baseline commit recorded in
# docs/spec/render-core-contract.md (c5bf994b6de6f562564037aed00902ef50e51fd7).
# The host-layer refactor in the Issue #6 PR removes the kernel from
# MultiSlicer.cpp, so this script reads the file at a given revision.
#
# Usage:
#   ref/extract_kernel.sh                 # regen to .tmp/ref-extract and diff
#   ref/extract_kernel.sh --write         # overwrite ref/*.inc in place
#   ref/extract_kernel.sh --source <rev>   # git revision holding legacy sources
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
SOURCE_REV="${SOURCE_REV:-c5bf994b6de6f562564037aed00902ef50e51fd7}"
MODE=check
if [ "${1:-}" = "--write" ]; then MODE=write; fi
if [ "${1:-}" = "--source" ]; then SOURCE_REV="$2"; fi

PROVENANCE_CPP=$(cat <<PVEOF
// ---------------------------------------------------------------------------
// VERBATIM EXTRACT from MultiSlicer.cpp @ ${SOURCE_REV}
// (lines 41-48 and 202-643 of the baseline blob; see ref/extract_kernel.sh).
// Do not edit. Regenerate with: ref/extract_kernel.sh
// ---------------------------------------------------------------------------
PVEOF
)
PROVENANCE_H=$(cat <<PVEOF
// ---------------------------------------------------------------------------
// VERBATIM EXTRACT from MultiSlicer.h @ ${SOURCE_REV}
// (lines 57-155 of the baseline blob; see ref/extract_kernel.sh).
// Do not edit. Regenerate with: ref/extract_kernel.sh
// ---------------------------------------------------------------------------
PVEOF
)

OUTDIR=".tmp/ref-extract"
mkdir -p "$OUTDIR/ae_stub"

git show "${SOURCE_REV}:MultiSlicer.cpp" | sed -n '41,48p;202,643p' > "$OUTDIR/kernel_body.inc"
git show "${SOURCE_REV}:MultiSlicer.h"   | sed -n '57,155p'        > "$OUTDIR/defs_body.inc"

{ echo "$PROVENANCE_CPP"; cat "$OUTDIR/kernel_body.inc"; } > "$OUTDIR/multislicer_kernel.inc"
{ echo "$PROVENANCE_H";   cat "$OUTDIR/defs_body.inc";   } > "$OUTDIR/ae_stub/kernel_defs.inc"

for f in multislicer_kernel.inc ae_stub/kernel_defs.inc; do
  if ! diff -u "ref/$f" "$OUTDIR/$f" > "$OUTDIR/diff-$(basename "$f").log"; then
    if [ "$MODE" = "write" ]; then
      cp "$OUTDIR/$f" "ref/$f"
      echo "updated ref/$f"
    else
      echo "MISMATCH: ref/$f differs from the verbatim extract @ ${SOURCE_REV}" >&2
      cat "$OUTDIR/diff-$f.log" >&2
      exit 1
    fi
  fi
done

[ "$MODE" = "write" ] || echo "OK: ref extracts match the verbatim baseline @ ${SOURCE_REV}"
