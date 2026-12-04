#!/usr/bin/env bash
# Run on an allocated node under the site's Feather Mesh consumer identity.
set -euo pipefail

if [[ $# != 5 ]]; then
    echo "usage: canary.sh CLIENT_PROJECT PROVIDER_SERVING PRODUCT VERSION IMAGE" >&2
    exit 2
fi
project=$1
serving=$2
scratch=$(mktemp -d "${SLURM_TMPDIR:-${TMPDIR:-/tmp}}/feam-canary.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT

apptainer exec --contain --cleanenv --pwd / \
    --bind "$project:$project:ro" --bind "$serving:$serving:ro" \
    --bind "$scratch:/tmp:rw" --env FEAM_CACHE_DIR=/tmp/feam-cache \
    "$5" /usr/local/bin/feam --project "$project" --format json \
    resolve "$3" --version "$4" --verify-integrity
