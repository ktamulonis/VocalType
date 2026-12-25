#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
test "$(uname -m)" = x86_64
source scripts/fedora-env.sh
if [[ ${1:-} != --package-only ]]; then
  npm ci
  npm run build
  sh scripts/build-worker.sh
  bash scripts/fedora-engines.sh
fi
rpmbuild --define "_topdir $PWD/target/rpm" --define "source_root $PWD" -bb packaging/fedora/vocaltype.spec
cd target/rpm/RPMS/x86_64
sha256sum vocaltype-0.1.0-0.3.beta3*.rpm > SHA256SUMS
sha256sum --check SHA256SUMS
