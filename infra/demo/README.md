# Ubuntu demo operator guide

Use this guide on the operator Mac for private inventory, read-only preflight, and isolated terminal diagnostics. Follow [participant service provisioning](PROVISIONING.md) for installation, [site lifecycle](SITE_LIFECYCLE.md) for start, stop and archive handling, [browser access](BROWSER_ACCESS.md) for public routing, or [workspace recovery](../../web_demo/RECOVERY.md) for an uncertain participant job. [Dated deployment evidence and open gates](../../docs/ubuntu_web_dev_demo_acceptance.md)

## Toolchain

The [toolchain lock](toolchain.json), [Python requirements](requirements-dev.lock), [Go module](../../web_demo/go.mod) and Terraform provider lockfiles record the versions. Use the repository's Go toolchain, isolated Python 3.13 environment and Ansible controller on the Mac. The native image and Rust build run on Linux with their pinned architecture, libraries and Cargo lock. Install the matching Playwright Chromium in the operator test environment. The offline Ubuntu 24.04 VM has pinned QEMU packages and a verified cloud image. [Developer checks and environment setup](../../web_demo/README.md#developer-validation)

## Local checks

Run from the repository root after the [development install](../../web_demo/README.md#developer-validation):

```bash
python infra/demo/scripts/check.py
```

This runs offline schema/semantic tests, Bash syntax, Ansible syntax and offline
lint. It uses temporary Ansible/cache directories instead of the user's home.
No inventory connection or VM mutation is performed by this check command.

## Private read-only preflight

Copy [example.yml](ansible/inventories/example.yml) into an operator-private
inventory and replace the reserved placeholder host/user. Verify the SSH host
key independently; strict host checking stays enabled. Do not use a real
inventory in public CI. Use the operator’s current approved roster, consent records and exact dataset grants.

```bash
export ANSIBLE_HOME=/tmp/feam-web-w0-ansible
export ANSIBLE_LOCAL_TEMP=/tmp/feam-web-w0-ansible/tmp
ansible-playbook -i .local/demo-deployment/inventory.yml infra/demo/ansible/preflight.yml
```

The playbook suppresses raw output, reporting only probe exit codes. For a
private evidence file, stream the script directly over verified SSH:

```bash
umask 077
ssh -o BatchMode=yes -o StrictHostKeyChecking=yes operator@ubuntu.example.invalid \
  'python3 -' < infra/demo/scripts/preflight.py > .local/demo-deployment/preflight.json
```

No packages/accounts/mounts/services are changed. Expected missing resources
and permission-denied probes must be reviewed, not converted to empty results.
W0 preceded delegated sudo access, so the owner supplied these exact read-only
commands' output; the [reviewed evidence](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w0-privileged-preflight.json)
closes that gate. The deployment account now supports noninteractive sudo.
Use the same probes with `sudo -n` through that account when a fresh inventory
is needed before later provisioning; keep raw workload details private:

```bash
sudo docker ps -a --format '{{.ID}} {{.State}}'
sudo docker info --format 'root={{.DockerRootDir}} driver={{.Driver}} cgroup={{.CgroupVersion}}'
sudo losetup --list --output NAME,BACK-FILE
sudo aa-status
```

These inspect existing resources; they are not the W1 bootstrap. A failed
Docker command is unknown inventory, not zero containers. Reviewed future mutation
scope: only `/home/feam-service-data` on its verified private UUID,
the seven named FEAM service accounts, dedicated systemd/socket configuration
and a non-overlapping runner subordinate-ID range. Recheck collisions before
mutation; preserve the current Docker daemon and other disk. No host changes
are authorized by example placeholders alone.

## Unattended Ubuntu deployment access

Verified on 2026-09-25 after owner setup: the dedicated `feam-deploy` account
authenticates with the operator Mac's `~/.ssh/feam_ubuntu_deploy` key, and
`sudo -n id -u` returns `0` without prompting. See the
[access record](https://github.com/STRK-Solutions/Feather-Mesh/blob/08d121c55419cfcf5ce01d5d8b7c1a7fcc0873ee/docs/ubuntu_web_dev_demo_workplan.md#ubuntu-deployment-access-verified-2026-09-25).
The account has full host-root capability, not a command-restricted helper.
Use it only for authorized work within the reviewed FEAM scope. Reboot timing,
public exposure, invitations, purchases and live inference retain their own gates.

Read the verified host address from private inventory, then check access from MAC:

```bash
ssh -i "$HOME/.ssh/feam_ubuntu_deploy" \
  -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=yes \
  -o ConnectTimeout=10 feam-deploy@"${FEAM_UBUNTU_HOST:?set from private inventory}" \
  'id -un; sudo -n id -u'
```

For delegated Ansible operations, configure the private inventory with
`ansible_user: feam-deploy`,
`ansible_ssh_private_key_file: ~/.ssh/feam_ubuntu_deploy`, and SSH options
`-o IdentitiesOnly=yes -o StrictHostKeyChecking=yes -o BatchMode=yes`.
The host/deploy playbooks already use `become: true`; no interactive sudo
password handoff is needed. These are inventory instructions, not a claim that
the new account has already run a full Ansible converge.

Keep this deployment login separate from the seven runtime service accounts.
Preserve W1's recorded `feam_operator_uid`, browser socket ACL and private output
directory ownership when changing the Ansible login. The key and real host
address stay out of Git, images, public CI and logs. No password or key contents
need to be supplied in chat. Keep the original owner login for recovery.

When delegation ends, the owner can remove its sudo rule and future key access
from the original Ubuntu account:

```bash
sudo rm /etc/sudoers.d/90-feam-deploy
sudo rm /home/feam-deploy/.ssh/authorized_keys
sudo visudo -c
```

This does not terminate existing sessions or already-running root commands;
finish or stop those separately before considering delegation fully revoked.

## Disposable Linux target

The new CI workflow selects native `ubuntu-24.04` x86-64 for locked Rust builds
and W0 checks. A workflow definition is not a measured successful run. Hosted
CI covers compilation and offline application checks. It is not treated as
proof of full-system first/second converge, rootless boot, mount loss or reboot.

The owner authorized a local disposable VM on Ubuntu during W0. The tested
[VM manager](scripts/disposable_vm.py) extracts checksum-verified Ubuntu QEMU
packages from [the package lock](scripts/ubuntu-vm-packages.lock.json) into
`~/feam-w0-vm`, verifies the signed/pinned cloud image and creates
one guest with 2 vCPUs, 2 GiB RAM and a 16 GiB maximum virtual disk. It needs no
host sudo/package installation. Because KVM is absent, it uses TCG; that is a
full-system functional target, not a performance benchmark. It refuses an
existing directory without its ownership marker and never reinitializes a disk.

On Ubuntu, with these repository scripts available, initial setup is:

```bash
python3 infra/demo/scripts/disposable_vm.py prepare --probe infra/demo/tests/full_vm_probe.sh
python3 infra/demo/scripts/disposable_vm.py start
python3 infra/demo/scripts/disposable_vm.py status
```

The current prepared copy also resides at `~/feam-w0-vm/source/disposable_vm.py`;
do not run `prepare` again on that existing VM. SSH is bound only to Ubuntu's
loopback port 22371, with separately generated disposable keys and a pinned
guest host key. On Ubuntu, reach the guest with:

```bash
ssh -p 22371 -i ~/feam-w0-vm/guest_access \
  -o StrictHostKeyChecking=yes -o UserKnownHostsFile=~/feam-w0-vm/known_hosts \
  feamtest@127.0.0.1
```

The guest automatically runs the W0 probe once through cloud-init, with exit
status and output under `/var/log/feam-w0-probe.{exit,log}`. For an explicit
repeat, run **inside the disposable guest only**:

```bash
sudo bash /opt/feam-w0/full_vm_probe.sh --confirm-disposable
```

The script refuses non-VM/non-Ubuntu/non-x86-64/non-systemd targets, creates one
64 MiB temporary ext4 loop filesystem, verifies UUID/remount persistence and a
transient constrained systemd unit, then unmounts/removes its own scope. It does
not install dependencies or reconfigure namespaces. W0 execution passed on the
actual QEMU guest; [artifact provenance](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w0-linux-artifacts.json)
records the image/package/probe hashes. Reboot and rootless enforcement tests
are W1/W7, not implied by this probe.

For a graceful stop, on the Ubuntu host:

```bash
python3 ~/feam-w0-vm/source/disposable_vm.py stop
python3 ~/feam-w0-vm/source/disposable_vm.py status
```

Wait for `stopped` before any explicit cleanup; the command does not delete
the VM or its keys/evidence. No public port, autostart or replacement host is
configured. Start it explicitly for later integration work.

Native FEAM compilation uses a separate `~/feam-w0-vm/native-build` scope on
the physical x86-64 Ubuntu host. Transfer a reviewed `git archive` of
`feather-mesh/` as `source.tar` with `source.tar.sha256`, then run
[native_build.sh](scripts/native_build.sh) in a bounded user systemd unit:

```bash
systemd-run --user --wait --pipe --collect --unit=feam-w0-native-build \
  --property=MemoryMax=4G --property=CPUQuota=200% --property=TasksMax=256 \
  --property=Nice=10 bash infra/demo/scripts/native_build.sh
```

The script verifies the official Rust 1.94.0 archive checksum and installs only
the needed components into that scope, builds the locked hosted-capable release
with two jobs, and records its digest. A repeated run refuses a changed source
archive against an existing extracted tree. This passed in W0. The repository
also supplies [linux_checks.py](scripts/linux_checks.py) to bootstrap locked
Python checks inside that scope when host `ensurepip` is absent; it verifies a
pinned pip wheel and does not alter system Python.

## Private terminal diagnostics

The private W1 smoke environment is retained for diagnostic use. It has two 2-GiB ext4 slots, a 20-GiB runner volume and a bounded 1-MiB/64-inode socket tmpfs. Only the disposable VM uses a smaller 4-GiB runner. The slot inventory records the backing inode, device and filesystem UUID. A matching path alone is insufficient. Inspect the rootless user service, live linger registration and socket ACLs. The gateway can reach its frontend socket, and only the controller receives the dedicated runner’s Docker socket. Container UID 1000 maps to host 200999 in the reviewed range. The container has no network, a read-only root, dropped capabilities, noexec workspace and bounded CPU, memory and PIDs.

For an authorized private installation, use the reviewed inventory, verified `feam_parent_uuid`, dedicated operator UID and pinned artifact values. The [host playbook](ansible/host.yml) provisions the reviewed scope. The [W1 deployment playbook](ansible/deploy-w1.yml) initializes a new empty slice and preserves occupied slots for reconciliation. The [bundle builder](scripts/build_w1_bundle.py) and [operator bootstrap](scripts/owner_bootstrap_w1.sh) take a reviewed bundle and expected SHA-256. The original recipe contains exact image build, repeated converge and reset procedures. [September private bootstrap commands and limits](https://github.com/STRK-Solutions/Feather-Mesh/blob/08d121c55419cfcf5ce01d5d8b7c1a7fcc0873ee/infra/demo/W1.md) · [Pinned artifacts](../../docs/evaluations/web-demo/w1-artifacts.json)

From the repository root, run the locked validation interpreter:

```bash
python -m unittest discover -s infra/demo/tests/w1 -p 'test_*.py' -v
```

Forward the registered frontend socket from the Mac and leave the SSH process running.

```bash
ssh -o StrictHostKeyChecking=yes -o ExitOnForwardFailure=yes -N \
  -L 127.0.0.1:18771:/run/feam-w1-proxy/http.sock OPERATOR@PRIVATE_HOST
```

From the repository root in a second Mac shell, run the browser check.

```bash
python infra/demo/tests/w1/browser_smoke.py \
  --credential-file PRIVATE_CREDENTIAL_FILE --output PRIVATE_BROWSER_RESULT
```

The private proxy accepts the exact local origin, username `operator` and the generated private credential. Inside the constrained image, run `python /opt/feam/image_smoke.py` for the native table, known raster window and project symlink. Test-only temporary executables require their own executable tmpfs. Keep the runtime workspace noexec. Use [socket-probe checks](tests/w1/socket_probe.py), the [container limits probe](tests/w1/container_probe.py), and the [disposable guest mount-fault regression](tests/w1/mount_faults.py) only in their intended environments. For ordinary participant lifecycle, use the [site runbook](SITE_LIFECYCLE.md).
