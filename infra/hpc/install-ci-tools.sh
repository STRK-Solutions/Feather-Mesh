#!/usr/bin/env bash
# Install the Linux amd64 release tools on a disposable Ubuntu 24.04 runner.
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd "$work"

curl -fsSL --retry 3 -o apptainer.deb \
    https://github.com/apptainer/apptainer/releases/download/v1.6.0/apptainer_1.6.0_amd64.deb
curl -fsSL --retry 3 -o oras.tgz \
    https://github.com/oras-project/oras/releases/download/v1.3.0/oras_1.3.0_linux_amd64.tar.gz
sha256sum --check <<'SUMS'
39f4a8f102e1922a90ba13f8b18fb6a0f8cc20958f5c4e51e1926c728fb337be  apptainer.deb
6cdc692f929100feb08aa8de584d02f7bcc30ec7d88bc2adc2054d782db57c64  oras.tgz
SUMS
sudo apt-get update -qq
sudo apt-get install -y ./apptainer.deb
tar -xzf oras.tgz oras
sudo install -m 0755 oras /usr/local/bin/oras
apptainer version
oras version
