#!/usr/bin/env bash
# One serialized publisher per repository. The input is an already signed SIF.
set -euo pipefail
if [[ $# != 5 ]]; then
    echo "usage: publish.sh REPOSITORY VERSION GIT_COMMIT SIGNED_SIF PUBLIC_KEY" >&2
    exit 2
fi
repo=$1 version=$2 commit=$3 image=$4 key=$5
number='(0|[1-9][0-9]*)'
if ! [[ $version =~ ^v$number\.$number\.$number$ && $commit =~ ^[0-9a-f]{40}$ ]]; then
    echo "expected a final vMAJOR.MINOR.PATCH tag and a full Git commit" >&2
    exit 2
fi
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
tag="$version-amd64"
apptainer_auth=()
oras_auth=()
if [[ -n ${APPTAINER_AUTHFILE:-} ]]; then
    apptainer_auth=(--authfile "$APPTAINER_AUTHFILE")
    oras_auth=(--registry-config "$APPTAINER_AUTHFILE")
fi

verify_release() {
    apptainer verify --key "$key" "$1"
    apptainer inspect --json "$1" | jq -e --arg version "$version" --arg commit "$commit" \
        '.data.attributes.labels | .["org.opencontainers.image.version"] == $version and
        .["org.opencontainers.image.revision"] == $commit' >/dev/null
}

verify_release "$image"
# This staging tag also initializes a new package. A failed tag listing must
# abort publication, since an unavailable registry cannot establish absence.
apptainer push "${apptainer_auth[@]}" "$image" "oras://$repo:candidate-amd64"
tags=$(oras repo tags "${oras_auth[@]}" "$repo")
if grep -Fxq "$tag" <<< "$tags"; then
    # A retried build can have a different SIF timestamp or signature. Reuse
    # the published release only after authenticating its signed build labels.
    digest=$(oras resolve "${oras_auth[@]}" "$repo:$tag")
else
    digest=$(oras resolve "${oras_auth[@]}" "$repo:candidate-amd64")
fi
[[ $digest =~ ^sha256:[0-9a-f]{64}$ ]]
apptainer pull --disable-cache "${apptainer_auth[@]}" "$work/published.sif" "oras://$repo@$digest"
verify_release "$work/published.sif"
if ! grep -Fxq "$tag" <<< "$tags"; then
    cmp "$image" "$work/published.sif"
    oras tag "${oras_auth[@]}" "$repo@$digest" "$tag"
fi

# A delayed or retried older release must not move the cluster channel back.
newest=$(printf '%s\n' "$tags" "$tag" | grep -E "^v$number\.$number\.$number-amd64$" | LC_ALL=C sort -V | tail -n 1)
if [[ $newest == "$tag" ]]; then
    oras tag "${oras_auth[@]}" "$repo@$digest" stable-amd64
fi
checksum=$(sha256sum "$work/published.sif")
printf 'Release %s:%s\nOCI manifest %s\nSigned SIF sha256:%s\n' "$repo" "$tag" "$digest" "${checksum%% *}"
