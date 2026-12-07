#!/usr/bin/env bash
# End-to-end test on a disposable Linux amd64 runner with Apptainer.
set -euo pipefail
image=$1 version=$2 commit=$3
work=$(mktemp -d "${RUNNER_TEMP:-/tmp}/feam-registry.XXXXXXXX")
registry_pid=
cleanup() {
    if [[ -n $registry_pid ]]; then
        kill "$registry_pid" 2>/dev/null || true
        wait "$registry_pid" 2>/dev/null || true
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT
host=registry.feam.test
port=5443
curl -fsSL --retry 3 -o "$work/registry.tgz" \
    https://github.com/distribution/distribution/releases/download/v3.1.1/registry_3.1.1_linux_amd64.tar.gz
printf '%s  %s\n' 6f330a3ba9ea1d23a6ee189f449d792595240585bb2f159123d76ac594f70dd8 \
    "$work/registry.tgz" | sha256sum -c -
tar -xzf "$work/registry.tgz" -C "$work" registry
openssl req -x509 -newkey rsa:2048 -noenc -days 1 -subj "/CN=$host" \
    -addext "subjectAltName=DNS:$host" -keyout "$work/tls.key" -out "$work/tls.crt" 2>/dev/null
writer_token=$(openssl rand -hex 20)
reader_token=$(openssl rand -hex 20)
printf '%s\n' "$writer_token" | htpasswd -niB publisher > "$work/users"
printf '%s\n' "$reader_token" | htpasswd -niB updater >> "$work/users"
cat > "$work/registry.yml" <<EOF
version: 0.1
storage:
  filesystem:
    rootdirectory: "$work/blobs"
auth:
  htpasswd:
    realm: "Feather Mesh test"
    path: "$work/users"
http:
  addr: "127.0.0.1:$port"
  tls:
    certificate: "$work/tls.crt"
    key: "$work/tls.key"
EOF
"$work/registry" serve "$work/registry.yml" > "$work/registry.log" 2>&1 &
registry_pid=$!
if ! getent ahostsv4 "$host" | awk '$1 == "127.0.0.1" { found=1 } END { exit !found }'; then
    printf '127.0.0.1 %s\n' "$host" | sudo tee -a /etc/hosts >/dev/null
fi
cat /etc/ssl/certs/ca-certificates.crt "$work/tls.crt" > "$work/ca-bundle.crt"
export SSL_CERT_FILE="$work/ca-bundle.crt" NO_PROXY="$host,${NO_PROXY:-}"
export no_proxy="$NO_PROXY"
curl -fsS --cacert "$SSL_CERT_FILE" --user "publisher:$writer_token" \
    --retry-connrefused --retry 5 "https://$host:$port/v2/" || {
    cat "$work/registry.log" >&2
    exit 1
}
repo="$host:$port/feather-mesh"
export DOCKER_CONFIG="$work/publisher"
mkdir "$DOCKER_CONFIG"
export APPTAINER_AUTHFILE="$DOCKER_CONFIG/config.json"
printf '%s' "$writer_token" | oras login --registry-config "$APPTAINER_AUTHFILE" \
    --username publisher --password-stdin "$host:$port"
printf '%s' "$reader_token" | oras login --registry-config "$work/reader.json" \
    --username updater --password-stdin "$host:$port"
unset writer_token reader_token
for auth in "$APPTAINER_AUTHFILE" "$work/reader.json"; do
    jq -e --arg host "$host:$port" '.auths[$host].auth | strings | length > 0' "$auth" >/dev/null
done

openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out "$work/test.key" 2>/dev/null
openssl pkey -in "$work/test.key" -pubout -out "$work/test.pub"
publish() {
    bash infra/hpc/publish.sh "$repo" "$1" "$commit" "$2" "$work/test.pub"
}
cp "$image" "$work/signed.sif"
chmod u+w "$work/signed.sif"
apptainer sign --key "$work/test.key" "$work/signed.sif"
publish "$version" "$work/signed.sif"
digest=$(oras resolve "$repo:$version-amd64")
test "$digest" = "$(oras resolve "$repo:stable-amd64")"
printf '{"auths":{}}\n' > "$work/anonymous.json"
if oras resolve --registry-config "$work/anonymous.json" "$repo:stable-amd64"; then
    echo 'test registry unexpectedly allowed an anonymous pull' >&2
    exit 1
fi
# Repeat through the existing-version path.
publish "$version" "$work/signed.sif"
test "$digest" = "$(oras resolve "$repo:$version-amd64")"

FEAM_EXECUTABLE="$PWD/feather-mesh/target/release/mesh_cli" \
    bash feather-mesh/scripts/tui_agent_stage1_demo.sh "$work/fixture"
canary=(bash "$PWD/infra/hpc/canary.sh" "$work/fixture/client with spaces" \
    "$work/fixture/provider/serving" product://climate/observations v1)
poll() {
    env -u APPTAINER_AUTHFILE DOCKER_CONFIG="$work/empty" python3 infra/hpc/update.py \
        --root "$work/site" update --repository "$repo" --authfile "$work/reader.json" \
        --key "$1" --canary "${canary[@]}"
}
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out "$work/wrong.key" 2>/dev/null
openssl pkey -in "$work/wrong.key" -pubout -out "$work/wrong.pub"
if poll "$work/wrong.pub"; then
    echo 'unexpectedly accepted an image signed by a different key' >&2
    exit 1
fi
test ! -e "$work/site/current.sif"
poll "$work/test.pub"
cmp "$work/site/current.sif" "$work/signed.sif"
pinned=$(realpath -e "$work/site/current.sif")

oras manifest fetch --output "$work/manifest.json" "$repo@$digest"
python3 infra/hpc/update.py --root "$work/offline" import "$digest" --image "$work/signed.sif" \
    --manifest "$work/manifest.json" --key "$work/test.pub" --canary "${canary[@]}"
cmp "$work/offline/current.sif" "$work/site/current.sif"
sudo unshare --net -- apptainer exec --contain --cleanenv "$work/offline/current.sif" python /opt/feam/pilot/qualify.py

# Exercise publication order, job pinning, and a persistent site rollback with
# two distinct signed builds. Both versions exist only in this test registry.
patch=${version##*.}
next_version="${version%.*}.$((patch + 1))"
apptainer build --fakeroot --force --build-arg "revision=$commit" --build-arg "version=$next_version" \
    "$work/next.sif" infra/hpc/feam.def
apptainer sign --key "$work/test.key" "$work/next.sif"
publish "$next_version" "$work/next.sif"
next_digest=$(oras resolve "$repo:$next_version-amd64")
test "$next_digest" != "$digest"
publish "$version" "$work/signed.sif"
test "$(oras resolve "$repo:stable-amd64")" = "$next_digest"
poll "$work/test.pub"
cmp "$work/site/current.sif" "$work/next.sif"
cmp "$pinned" "$work/signed.sif"
python3 infra/hpc/update.py --root "$work/site" rollback "$digest" --key "$work/test.pub"
poll "$work/test.pub"
test "$(realpath -e "$work/site/current.sif")" = "$pinned"

unlink "$work/fixture/client with spaces/peers/nearby-climate"
if "${canary[@]}" "$work/site/current.sif"; then
    echo 'canary unexpectedly resolved through a removed peer' >&2
    exit 1
fi

# Simulate an existing version tag containing an unrelated registry artifact.
# A release retry must leave both that tag and the good channel untouched.
(cd "$work" && oras push "$repo:foreign" tls.crt:application/x-pem-file)
foreign=$(oras resolve "$repo:foreign")
oras tag "$repo@$foreign" "$version-amd64"
if publish "$version" "$work/signed.sif"; then
    echo 'unexpectedly replaced an existing version tag' >&2
    exit 1
fi
test "$foreign" = "$(oras resolve "$repo:$version-amd64")"
test "$next_digest" = "$(oras resolve "$repo:stable-amd64")"
