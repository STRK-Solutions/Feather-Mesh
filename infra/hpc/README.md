# Feather Mesh on Apptainer

The [HPC workflow](../../.github/workflows/hpc.yml) publishes the Linux x86-64
`feam` CLI as a native, signed SIF in `ghcr.io/strk-solutions/feather-mesh-hpc`.
A transfer host polls `stable-amd64`, verifies the release, and runs a blocking
compute-node canary before switching `current.sif` on shared storage. Batch
jobs can use the installed image with no registry access.

For v0.2.0, start with the digest-pinned download, signature check and expected scientific results. [Signed image quickstart](../../docs/releases/v0.2.0.md)

Provision the transfer host with the public key from its approved release tag. The updater checks the SIF signature with that key. [Release verification key](release-public.pem)

The 0.2.0 image definition packages a matching CLI and SDK wheel, pinned Linux amd64 reader dependencies, installed Python and system package inventories, and a native Parquet/GeoTIFF smoke test. The wheel is under `/opt/feam/wheels`, the locked Rust graph is in `/opt/feam/Cargo.lock`, and `/opt/feam/SHA256SUMS` covers the CLI, wheel and inventories. The Linux packaging workflow exercises signed offline import and the reader pilot in a network-isolated process. The cluster acceptance procedure uses an independently pinned image and site data. [Scientific pilot and recovery](PILOT.md)

## Publish a release

1. In GitHub, protect tags matching `v*` with a tag ruleset. Restrict creation,
   updates, and deletion to release maintainers. Configure the `hpc-release`
   Actions environment to allow these protected release tags. Give the workflow
   write access to the GHCR package. Keep it the sole writer of the release
   and channel tags.
2. Generate a dedicated release key on a trusted machine. Save the private
   PEM as the environment secret `HPC_SIF_SIGNING_KEY_PEM`. Set the environment
   variable `HPC_SIF_PUBLIC_KEY_PEM` to the public PEM. Provision that public
   key independently on each transfer host.

   ```sh
   umask 077
   openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out release-private.pem
   openssl pkey -in release-private.pem -pubout -out release-public.pem
   ```

3. Tag the intended commit with a final version such as `v0.2.0` and push that
   tag. CI runs the [Rust and adapter checks](../../.github/workflows/rust.yml)
   on the tagged commit. It builds with the Cargo lockfile and pins the base
   image and Linux tools. A disposable TLS registry exercises the full
   publisher, signature check, peer read, and offline import with a test key.
   Only the protected tag job can use the release key and `packages: write`.
4. The release job signs the tested SIF, uploads it via `oras://`, then pulls it
   by manifest digest and checks its bytes, signature, version, and Git revision.
   It assigns `v0.2.0-amd64` once. A retry reuses the signed release at that
   tag after verifying its identity. The newest final version becomes
   `stable-amd64`. The job summary records the OCI manifest digest and SIF
   checksum. The Git tag versions the image and `feam --version` reports the
   Cargo package version. Rerun a failed or superseded tag job to complete publication.

Apptainer and ORAS read the same Docker-format credentials. CI authenticates
with its repository token. A public package supports anonymous pulls. For a
private GHCR package, give the updater identity package read access. Log in
interactively with a classic token scoped to `read:packages`. Use an auth file
in a private transfer-host directory, for example with the following commands.
[GitHub Container Registry](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry) · [Apptainer OCI registries](https://apptainer.org/docs/user/latest/registry.html)

```sh
umask 077
export FEAM_HPC_AUTHFILE=/var/lib/feam-transfer/ghcr.json
oras login --registry-config "$FEAM_HPC_AUTHFILE" --username "$GHCR_READER" ghcr.io
```

## Install on a cluster

For registry pulls, the transfer host needs Python 3.11+, ORAS, Apptainer,
and outbound HTTPS to the registry and its blob endpoints. CI uses Apptainer 1.6.0 and ORAS 1.3.0.
Test connectivity from the intended host with
`apptainer pull probe.sif oras://ghcr.io/apptainer/alpine`.
Compute nodes need x86-64 Linux, Apptainer, a node-local temporary directory,
and read access to the image and fixture. Use a persistent shared directory
that supports locking, symlinks, and atomic rename. Give only the updater
identity write access and grant the intended users read and traversal access.

Copy `update.py` and `canary.sh` to a shared tools directory. Choose a small
registered product reached through a client peer link. Its client project
and provider serving directory must be visible at the same absolute paths on
the compute nodes. For a disposable fixture, run the existing
[fixture setup](../../feather-mesh/scripts/tui_agent_stage1_demo.sh) with a
trusted native `FEAM_EXECUTABLE` and an empty absolute directory on that mount.
It creates the `client with spaces` and `provider/serving` paths used below.

```bash
tools=/shared/apps/feam-tools
root=/shared/apps/feam
fixture=/shared/test/feam
key=/etc/feam/release-public.pem
canary=(srun --nodes=1 --ntasks=1 --time=00:02:00 /bin/bash "$tools/canary.sh"
        "$fixture/client with spaces" "$fixture/provider/serving"
        product://climate/observations v1)
python3 "$tools/update.py" --root "$root" update --key "$key" --canary "${canary[@]}"
```

Add the site's account and partition to `srun` as needed. Run the updater and
its scheduled job as the same unprivileged identity so the job can read the
private staging directory. The canary binds both project paths read-only,
isolates its cache in node-local scratch, and resolves the pinned version with
integrity checking. A failed download, signature, or canary leaves the active
image available. Polls are serialized and a retry can finish an interrupted
activation. A site using PBS or another scheduler can supply its own blocking
launcher as the final `--canary` argument sequence.

### Schedule updates

On a transfer host with a persistent user systemd manager, install the provided
[service](systemd/feam-hpc-update.service) and [timer](systemd/feam-hpc-update.timer)
under `~/.config/systemd/user/`. Create `~/.config/feather-mesh/hpc.env`
for the updater account using site paths, for example

```ini
FEAM_HPC_TOOLS=/shared/apps/feam-tools
FEAM_HPC_ROOT=/shared/apps/feam
FEAM_HPC_KEY=/etc/feam/release-public.pem
FEAM_HPC_REPOSITORY=ghcr.io/strk-solutions/feather-mesh-hpc
FEAM_HPC_SLURM_ARGS="--nodes=1 --ntasks=1 --time=00:02:00"
FEAM_HPC_PROJECT="/shared/test/feam/client with spaces"
FEAM_HPC_SERVING=/shared/test/feam/provider/serving
FEAM_HPC_PRODUCT=product://climate/observations
FEAM_HPC_VERSION=v1
```

For private pulls set `FEAM_HPC_AUTHFILE` to a transfer-host-local auth file path
(mode `0600`). Set `PATH` in the environment file if Apptainer, ORAS, Python,
or Slurm are provided by the site's module system. Start one update and inspect
its result before enabling the fifteen-minute timer.

```sh
systemctl --user daemon-reload
systemctl --user start feam-hpc-update.service
journalctl --user -u feam-hpc-update.service -n 40
systemctl --user enable --now feam-hpc-update.timer
```

A site-managed timer or cron job can invoke the same `update.py` command.

### Pin a job and roll back

Resolve the symlink **at submission**. Pass the resulting immutable file as a
job argument. For example, use
`image=$(realpath -e "$root/current.sif") && sbatch analysis.sh "$image"`.
In the job, use `apptainer exec "$1" feam`
with the project's bind paths and arguments. The updater retains installed
images so queued jobs can reopen their original version.

Upgrading to 0.2 readers first keeps v1 manifests readable. The first v2
publication changes the schema of the entire provider manifest. Before rolling
a client back to 0.1, verify a v1-compatible provider view with current
withdrawals and grants. The image rollback below switches the installed
executable. [Provider upgrade and rollback](../../docs/releases/v0.2.0.md#upgrade-an-existing-provider)

```bash
python3 "$tools/update.py" --root "$root" rollback "$previous_oci_digest" --key "$key"
```

Rollback rechecks the installed image's signature and holds the displaced
digest across polls. A new channel digest can pass its own canary while an
older digest is held. When ready to retry the held digest, run
`python3 "$tools/update.py" --root "$root" unhold "$displaced_oci_digest"`.

## Restricted network routes

For a site registry, copy the approved artifact on a host with access to both
registries. Confirm the digest before assigning the site's channel. Configure
`--repository` or `FEAM_HPC_REPOSITORY` to use the mirror.

```bash
set -e
upstream=ghcr.io/strk-solutions/feather-mesh-hpc
mirror=registry.site.example/research/feather-mesh-hpc
digest=$(oras resolve "$upstream:v0.2.0-amd64")
oras cp "$upstream@$digest" "$mirror:v0.2.0-amd64"
test "$(oras resolve "$mirror:v0.2.0-amd64")" = "$digest"
oras tag "$mirror@$digest" stable-amd64
```

For offline transfer, export the signed SIF and **raw** OCI manifest on a
connected host. Obtain the expected OCI digest from the approved release.
Transfer both files through the site's file-transfer service.

```bash
apptainer pull feam.sif "oras://$upstream@$digest"
oras manifest fetch --output manifest.json "$upstream@$digest"
# On the transfer host inside the cluster
python3 "$tools/update.py" --root "$root" import "$digest" \
    --image feam.sif --manifest manifest.json --key "$key" --canary "${canary[@]}"
```

Import verifies the raw manifest against the approved OCI digest and the SIF
against the layer size and hash, then uses the same signature and compute
checks as a network update.

## Validation

Run `python3 -m unittest discover -s infra/hpc/tests -v` from the repository
root for updater failures, retry, concurrent polls, job pinning, rollback, and
offline checks. The [workflow](../../.github/workflows/hpc.yml) gives the
Linux build and [registry integration test](tests/registry.sh) commands.
The integration publishes two signed versions to a private TLS registry,
checks an independent pull credential, confirms that a delayed release keeps
the newer channel, and exercises job pinning, rollback, and offline import.

For target-site acceptance, record the cluster, architecture, Apptainer
version, registry route, activated digest, and compute job ID. Exercise a
failed canary and rollback with a previously submitted job. The
[peer-access HPC checklist](../../docs/data_access_hpc_checklist.md) tracks
separate-user access, filesystem behavior, and multi-node evidence.
