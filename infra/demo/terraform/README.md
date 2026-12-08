# Separate infrastructure lifecycles

These modules are implementation, not deployed acceptance. Terraform 1.14.5,
Cloudflare 5.22.0 and DigitalOcean 2.102.0 are locked. Each directory has its
own restricted operator state. Never combine the three into a disposable
cloud-host state or commit real tfvars/plans/state.

- `edge/`: dedicated Ubuntu Tunnel, per-host Access applications,
  reusable group-referencing policies and exact demo DNS. The default disables
  DNS and denies every tunnel route. Mutable group membership belongs only to
  the reconciler. No zone, registration, unrelated DNS, roster or API token
  resource is declared. Inspect/import existing demo resources first.
  `provisioned_sites` defaults to `["ubuntu"]`; the functional milestone creates
  no cloud tunnel. A previously provisioned cloud tunnel must remain explicitly
  listed to preserve it while shelved. Cloud selection requires an explicit
  scope change and inclusion in that set.
- `research-storage/`: private R2 Standard bucket with public `r2.dev` disabled,
  30-day `research/` expiry and `prevent_destroy`. Its separate state survives
  compute teardown. Collector expiry must use event time, not upload time.
- `cloud-host/`: proposed NYC3 8-vCPU/16-GiB Ubuntu VM plus separate 320-GiB
  service volume, explicit deployment tags and operator-only inbound SSH.
  No public web/Docker port, backup, reserved IP or research bucket is created.
  The recipe still needs cloud account availability and a reviewed live plan.

For each module, run:

```bash
terraform init -backend=false -input=false
terraform fmt -check
terraform validate
terraform test
```

The tests use mock providers and require no credentials. They cover disabled
routing, one selected site, receipt requirements, private archive retention,
fixed cloud quota and denial of unrestricted SSH. They do not prove real
Cloudflare permissions, Rules-language field validity, certificate trust,
mutable membership or deployment. Real API application and browser checks
remain necessary; mocked expression equality does not validate a Cloudflare rule.

For a real plan, move state to owner-only encrypted operator storage, supply
credential environment variables from a private secret file, inspect the
existing resources, and save the plan privately. A nonempty receipt hash is
an operator input, not evidence that readiness passed. Publish no route until
the actual gateway/identity/budget/archive gates and owner approval exist.
Never request `destroy` in the durable edge or research-storage directory as
part of disposable host teardown.

Cloud compute and R2 deployment are shelved for the Ubuntu demo. Keep durable edge and research state separate from disposable compute. If cloud work resumes, verify the current account, resource availability, exact reviewed quote, archive owner and plan before using the module.

Provider documentation: [Cloudflare](https://registry.terraform.io/providers/cloudflare/cloudflare/5.22.0/docs),
[DigitalOcean](https://registry.terraform.io/providers/digitalocean/digitalocean/2.102.0/docs).

## Shelved cloud-host volume

This module retains the approved NYC3 VM, **320 GiB** service volume and cost
scope. It leaves the new volume unformatted. The provider's volume size is
specified in GiB; no implicit decimal conversion or larger allocation is
needed. [DigitalOcean Terraform volume resource](https://registry.terraform.io/providers/digitalocean/digitalocean/latest/docs/resources/volume)

Only the root operator invokes `infra/demo/scripts/cloud_volume.py`. The helper
does not allocate cloud resources, discover a replacement disk, resize storage
or grant sudo to application services. Existing devices and filesystems are
preserved. The exact Terraform output `service_volume_bootstrap` binds the
deployment, volume ID/name, droplet, approved quote hash, NYC3 region, size and
fixed mount. Retain it in the private operator vault with the Terraform state.

After an approved **fresh creation**, export that JSON to a private file and
install it root-owned, mode 0600 on the intended droplet. Verify the provider's
attachment matches its volume and droplet IDs before invoking the helper.
The explicit `--new-volume-id` assertion means the operator has established
that this resource was just created for this deployment. Signature absence
alone cannot prove that arbitrary raw data is disposable. Do not use this
operation on an imported, previously attached or unidentified volume.

```bash
# From the repository root on the operator machine, using the reviewed, initialized state.
# Select an existing mode-0700 directory outside the checkout.
: "${PRIVATE_OPERATOR_DIR:?Set the absolute path to your private operator directory}"
umask 077
terraform -chdir=infra/demo/terraform/cloud-host output -json service_volume_bootstrap > "$PRIVATE_OPERATOR_DIR/cloud-volume.json"
shasum -a 256 "$PRIVATE_OPERATOR_DIR/cloud-volume.json"
# Transfer the exact bytes to /etc/feam/cloud-volume.json, owner root, mode 0600.

```

On the approved droplet, run the reviewed helper from its installed directory. Supply the reviewed hash and fresh volume UUID.

```bash
sudo python3 cloud_volume.py inspect --manifest /etc/feam/cloud-volume.json \
  --confirm-sha256 REVIEWED_FILE_SHA256
sudo python3 cloud_volume.py initialize --manifest /etc/feam/cloud-volume.json \
  --confirm-sha256 REVIEWED_FILE_SHA256 --new-volume-id EXACT_NEW_VOLUME_UUID
```

`initialize` requires the exact stable provider device name, a writable whole
320 GiB disk, no partitions, mounts, device holders or swap, and no `wipefs`
or `blkid` signature. The provider's `/dev/disk/by-id/scsi-0DO_Volume_<name>`
link is stable across boot; `/dev/sdX` is not used as configured authority.
[DigitalOcean volume naming](https://docs.digitalocean.com/products/volumes/details/naming-conventions/)

It writes a durable root-only ownership intent before invoking `mkfs.ext4`
with 4 KiB blocks, 65,536 bytes per inode, 256-byte inodes, zero reserved blocks,
a 256 MiB journal, no discard and fully initialized inode tables/journal.
There is no force-format flag. The deployment UUID becomes the filesystem UUID.
These settings apply only to the new service volume, not the OS or existing
Ubuntu filesystems. Ext4 normally reserves 5% of blocks and the inode ratio
cannot be changed after creation. That default would violate this volume's
full-pool free-space budget. [mke2fs documentation](https://man7.org/linux/man-pages/man8/mke2fs.8.html)

The fixed `home-feam\x2dservice\x2ddata.mount` unit mounts that UUID at
`/home/feam-service-data` with `nosuid,nodev,noexec,nodiscard`. It has no
`nofail` fallback. Unknown mount units or nonempty unmounted directories are
refused. Child loop mount units must use `RequiresMountsFor=/home/feam-service-data`;
the W1 helper must check this root's containing filesystem UUID, rather than
the containing filesystem of `/home`. Set Ansible `feam_parent_uuid` to the
bootstrap filesystem UUID on cloud hosts. No application starts until the
ordinary storage, runtime and service checks pass.

If initialization is interrupted, retain the device and ownership intent.
Never delete the intent to retry formatting. Once the exact existing
filesystem passes inspection, the explicit `mount` mode may install/start the
matching mount unit without formatting. A partial or blank interrupted format
requires operator investigation and a separately reviewed fresh resource;
this helper does not repair or replay it. `verify` checks ownership, geometry,
the exact mounted UUID and current free-space floor without formatting.

### Capacity evidence and remaining gate

On 2026-09-25, e2fsprogs 1.47.0 on the existing Ubuntu host formatted a newly
created sparse regular-file model. It had 320 GiB logical size and used
1,618,432,000 physical bytes for the bounded experiment; the temporary directory
was removed immediately. No loop device or filesystem mount was used.
The [sanitized receipt](../../../docs/evaluations/web-demo/cloud-volume-format-model.json)
records 341,891,616,768 free bytes after formatting. After reserving the entire
269 GiB child pool, a conservative 48 GiB floor and an additional 1 GiB for
outer-filesystem metadata, 441,716,736 bytes remain. This is a format model,
not a mounted cloud-volume or ten-user capacity result.

The helper independently gates the real fresh mount using `statvfs`:

```text
available_bytes - 269 GiB >= max(20 GiB, ceil(filesystem_bytes * 0.15)) + 1 GiB
```

Keep all application artifacts inside their assigned child filesystems; do
not put backup archives or scratch data on the outer service filesystem.
After the full pool is physically allocated, run W1 storage verification and
this helper's `verify` mode again. A failed gate stops deployment within the
approved size; it does not increase the volume, reduce quotas or relax the
free-space floor. Actual cloud attachment, full allocation, mount ordering,
repeat converge, reboot and scoped teardown remain W9 acceptance work.

Local checks (no cloud access):

```bash
python3 -m unittest discover -s infra/demo/tests/w9 -p 'test_cloud_volume.py' -v
terraform -chdir=infra/demo/terraform/cloud-host fmt -check
terraform -chdir=infra/demo/terraform/cloud-host validate
terraform -chdir=infra/demo/terraform/cloud-host test
```
