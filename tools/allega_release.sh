#!/usr/bin/env bash
# Allega un pacchetto alla release, aggiornando insieme SHA256SUMS e il manifest firmato (chi
# aggiorna dall'app rifiuta un pacchetto che non è nel manifest). Un lavoro alla volta: SHA256SUMS
# è uno solo.
# Uso (CI): GH_TOKEN TAG VERSION RUN_NUMBER GITHUB_SHA [UPDATE_SIGNING_KEY] tools/allega_release.sh FILE
set -euo pipefail
F="$1"
[ -s "$F" ] || { echo "::error::manca $F"; exit 1; }
ok=0
for i in 1 2 3 4; do
  if gh release download "$TAG" -p SHA256SUMS --clobber; then ok=1; break; fi
  sleep $((i * 10))
done
[ "$ok" = 1 ] || { echo "::error::impossibile scaricare SHA256SUMS della release $TAG"; exit 1; }
grep -vF -- "  $F" SHA256SUMS > SHA256SUMS.tmp || true
sha256sum "$F" >> SHA256SUMS.tmp
mv SHA256SUMS.tmp SHA256SUMS
FILES=("$F" SHA256SUMS)
if [ -n "${UPDATE_SIGNING_KEY:-}" ]; then
  if [ "$TAG" = beta ]; then
    MVER="$VERSION+${RUN_NUMBER}-${GITHUB_SHA::7}"
    CHAN=beta
  else
    MVER="$VERSION"
    CHAN=stable
  fi
  cargo run --locked -q -p prep-core --bin prep -- sign-release \
    --version="$MVER" --channel="$CHAN" --sums=SHA256SUMS
  FILES+=(UPDATE_MANIFEST.json UPDATE_MANIFEST.sig)
fi
# GitHub a volte risponde 404 sul caricamento appena dopo la creazione della release: riprova
for i in 1 2 3 4; do
  gh release upload "$TAG" "${FILES[@]}" --clobber && exit 0
  sleep $((i * 15))
done
exit 1
