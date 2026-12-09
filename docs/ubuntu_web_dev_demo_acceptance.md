# Web demo acceptance index

September evidence links open the repository revision that contains the original records. Each entry describes the environment and date of its check.

For the latest dataset results in this record, see [October Ubuntu grants](#ubuntu-climate-release-on-october-31-2026), [November local CALMS validation](#calms-local-validation-on-november-14-2026), and [open delivery gates](#open-and-deferred-delivery-gates). These dated observations establish the environments shown.

**2026-10-03 cookie/reboot follow-up:** admin, portal and all seven workspace
Access applications now use SameSite Lax. The requested Ubuntu reboot completed;
five application services recovered and the on-demand connector was explicitly
started. The model broker failed on the existing expired allocation. All nine
unauthenticated login routes pass; the owner confirmed fresh admin/user logins
and subsequent refreshes work. Browser/version details and an independent
authenticated trace were not recorded. Account/workspace counts, settled
accounting and configuration hashes survived. See
[the scoped evidence](evaluations/web-demo/access-lax-reboot-20261003.json).
This does not establish full-demo reboot recovery or close U.07/U.G.

**2026-10-03 allocation/recovery follow-up:** the expired allocation is now
reconciled at US$0.009725 using all 105 provider records, and the never-installed
US$10 replacement is closed at zero. A new US$50 allocation is installed for
exactly 90 days through January 1, 2027 at 19:15:23 UTC; US$49.990275 remains
unallocated under the unchanged US$100 ceiling. Native/local Go checks pass.
All six application services and the connector are healthy. The exact uncertain
start was aborted without replay or file deletion; a fresh generation is Running
and two model requests settled successfully. The owner confirmed the terminal
and AI work after the fresh Start. See the
[recovery evidence](evaluations/web-demo/allocation-90d-recovery-20261003.json).
Full admin walkthrough and unattended reboot acceptance remain separate.

**2026-10-03 workspace navigation follow-up:** successful browser workspace
forms now return to the dashboard with HTTP 303. The participant page refreshes
while state/readiness is pending and reveals access automatically when ready.
Go regression checks and native builds pass; local Chromium verifies Start/Stop,
no duplicate submissions, disabled pending controls and refresh stopping at a
stable state. The gateway update is deployed with all health checks passing;
the active workspace, other service processes and current allocation survived.
The owner confirmed the deployed bug is fixed after the requested Stop/Start
check. [Evidence](evaluations/web-demo/workspace-action-navigation-20261003.json)
keeps local Chromium proof separate from owner-reported live acceptance.

September 25 checkpoint (historical; see the current follow-up above): **The Ubuntu participant demo was deployed; final
fresh admin-browser acceptance is unavailable.** U.01–U.06 have bounded evidence.
U.07's operator delivery is complete, but its fresh admin walkthrough and U.G
remain unchecked because the owner cannot complete email-PIN sign-in. See the
[operator handoff](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/ubuntu-operator-handoff-20260925.md).

Four admins and seven users are active after exact real Access reconciliation;
all seven have the appropriate role/workspace configuration and the users have
the approved climate release. Two real participant browser sessions passed data
reads and hosted interactions. Eleven live requests settled at US$0.003119 with
no outstanding reservation or unknown live cost. One model handle error was
rejected without writing and remains in the record; a fresh local reviewed copy
and separate explicit-handle denial succeeded. Guided history/no-tool mode and
one observed Help action passed. This is not five-of-five model success, a full
tutorial walkthrough or a quality benchmark.

Ordinary maintenance, repeat converge, spend retention and an independently
verified private Mac archive copy have evidence. The initial three-person PIN,
admin grant/reset/revocation and fake-run evidence remain separate. The fake
unknown cancellation remains unknown. Ten-user capacity, reboot, full recovery,
new held-out benchmarking and cloud/R2 acceptance remain deferred or shelved.

See the [open delivery gates](#open-and-deferred-delivery-gates) for remaining acceptance work and the [web contract](ubuntu_web_dev_demo_contract.md#deployment-boundaries) for architecture.
Earlier rows retain their original environment and scope; the final rows provide updated-release evidence.
The [Stage-1 acceptance](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/tui_agent_stage1_acceptance.md) remains unchanged and
does not establish browser, broker, Ubuntu, cloud or target-HPC acceptance.

| Environment | Evidence | What it establishes |
| --- | --- | --- |
| MAC | [W0 record](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w0-baseline.md) | Checkout baseline, contracts, configuration validation and toolchain checks. |
| LINUX | [W0 VM proof and native artifact](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w0-linux-artifacts.json) | Owner-authorized Ubuntu 24.04 x86-64 QEMU full VM passed systemd/cgroup/loop/remount checks. TCG is functional evidence only; VM is stopped and retained. Remote CI jobs are defined but not run. |
| UBUNTU | [W0 preflight/build](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w0-baseline.md#actual-ubuntu-preflight), [owner-run privileged evidence](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w0-privileged-preflight.json) | Read-only preflight and Ansible entrypoint (`changed=0`); native hosted FEAM release and 18 offline contract tests passed in isolated scope. Reviewed privileged inventory closes W0.06/W0.G with a dedicated provisioning scope. No demo runtime or capacity claim. |
| MAC / LINUX | [W1 execution record](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w1-progress.md), [artifact pins](evaluations/web-demo/w1-artifacts.json) | Go race/vet/native build and offline checks pass. Disposable QEMU proof covers resource/socket limits, mount faults, eager allocation and repair, persistence/reset, lingering recovery and real browser manual/fake exchanges. Functional evidence only. |
| UBUNTU | [W1 acceptance](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w1-ubuntu-acceptance.json), [browser](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w1-ubuntu-browser.json), [enforcement](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w1-ubuntu-enforcement.json) | Owner-run scoped provisioning and full manual/fake walkthroughs pass. Actual Chromium terminal, resource limits, identity/socket denial, private persistence/reset and `changed=0` converge pass. Lingering requires no login; existing Docker and host policies are preserved. Public edge, live inference, capacity/cloud and shared-host reboot are later gates. |
| MAC → UBUNTU | [Deployment access verification](https://github.com/STRK-Solutions/Feather-Mesh/blob/08d121c55419cfcf5ce01d5d8b7c1a7fcc0873ee/docs/ubuntu_web_dev_demo_workplan.md#ubuntu-deployment-access-verified-2026-09-25) | After owner setup, dedicated-key SSH returns `feam-deploy` and `sudo -n id -u` returns `0`, exit 0 without prompting. Authorized Ubuntu work can proceed without manual sudo handoffs. This proves administrative access only; no new Ansible converge, application, reboot or W2–W10 acceptance is claimed. |
| EDGE | [Domain activation and hostname decision](https://github.com/STRK-Solutions/Feather-Mesh/blob/08d121c55419cfcf5ce01d5d8b7c1a7fcc0873ee/docs/ubuntu_web_dev_demo_workplan.md#domain-activation-and-hostname-switch-2026-09-25), [Zero Trust onboarding](https://github.com/STRK-Solutions/Feather-Mesh/blob/08d121c55419cfcf5ce01d5d8b7c1a7fcc0873ee/docs/ubuntu_web_dev_demo_workplan.md#zero-trust-onboarding-confirmation-2026-09-25) | Owner confirms `613202690.xyz` is Active in Cloudflare and Zero Trust onboarding is complete; public DNS through two resolvers returns the assigned nameservers. DNS routes, HTTPS, Tunnel, Access and application readiness remain unverified; W8 is not complete. |
| MAC / Codex connection (historical prerequisite) | [Cloudflare connection record](https://github.com/STRK-Solutions/Feather-Mesh/blob/08d121c55419cfcf5ce01d5d8b7c1a7fcc0873ee/docs/ubuntu_web_dev_demo_workplan.md#cloudflare-connected-to-codex-2026-09-25) | Owner reports connection setup complete; the agent confirms Cloudflare tools are available in this session. At that prerequisite checkpoint no API request or mutation had been made; later account/R2 checks are below. Terraform/runtime authentication and W8 EDGE acceptance remain unverified. |
| CLOUD | Not run | No deployment, public exposure, paid resources or invitations. |

Later work has these additional bounded results:

| Environment | Evidence | What it establishes |
| --- | --- | --- |
| MAC | [W2–W7 progress](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w2-w7-progress.md), [W4](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w4-local-evidence.md), [W5](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w5-local-evidence.md), [W6](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w6-local-evidence.md), [W7 services](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w7-services-local-evidence.md) | Final Go race suite and vet pass; 95 offline Python tests, eight Ansible syntax checks, lint across 17 files and 12 Terraform mock tests pass. Context checks pass. Rust/PTY capture, real local climate readers, fake broker/accounting and operator recovery are separately recorded. These are not deployed service or live-model acceptance. |
| UBUNTU | [Finite storage pool](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w3-ubuntu-storage.json), [native FEAM build](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w7-native-feam.json), [native Go build](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w7-native-web.json), [image context](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w7-participant-image.json) | All sixteen filesystems fully reserved/mounted, repeat converge unchanged. Approved Rust and ten Go command binaries built natively; Go race/vet passed for that snapshot. Current collector carryover is newer. Image build and participant services remain pending under U; clean full-VM integration is deferred. Pipeline tools failed on missing ensurepip; no current installation was activated. |
| UBUNTU capacity model | [Cloud volume format model](evaluations/web-demo/cloud-volume-format-model.json) | Temporary sparse 320-GiB filesystem geometry supports the bounded pool plan; the owned temporary file was removed. It was not mounted and does not establish actual cloud capacity or statvfs admission. |
| EDGE archive | [Archive setup](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w6-r2-setup.json) | Approved private Standard ENAM bucket, 30-day research retention, no public domains; synthetic PUT/list/delete and empty-bucket check. Account MFA verified; S3 credentials received and checked locally. Ubuntu credential transfer, live collector readback and archive-survival checks were unexecuted and are now shelved. U.03 plans the local archive/Mac-copy path. |
| CLOUD account read-only | [Progress](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w2-w7-progress.md) | Supplied DigitalOcean credential authenticates; no existing droplets/volumes, approved size absent from account listing. No compute resources created; DigitalOcean shelved by owner. |

Current functional takeover evidence:

| Environment | Evidence | What it establishes |
| --- | --- | --- |
| UBUNTU | [U.01 prerequisites/image](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u01-ubuntu-prerequisites.json) | Repaired Python venv, pinned imports, participant image, installed SDK/native readers and synthetic hosted startup. Current reused Rust/adapter build inputs match. W1 preserved. |
| UBUNTU | [U.02 promoted release](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u02-ubuntu-release.json), [browser grant/readback](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u02-browser-grant.json) | Exact owner-approved immutable release promoted once; source/output hashes, real Polars/Rasterio and loopback STAC pass. A real admin browser grant gave A only the read-only release; installed SDK table and Rasterio window checks passed from its workspace. B had no mount and peer resolution was denied. U.02 is complete. |
| MAC / UBUNTU | [U.03 local archive](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u03-collector-local-archive.md), [deployed capture/stop/copy](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u03-fake-capture-archive.json), [W1 recovery](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u03-w1-runtime-recovery.json), [copy lifecycle](../infra/demo/SITE_LIFECYCLE.md) | U.03 passes: two zero-cost fake requests, one intentionally canceled unknown-cost request, correlated synthetic broker events, ordinary stop and eight verified Ubuntu archive objects. Four non-reviewer categories cannot read the archive/events database or reach research export. A separate owner-only Mac copy verified all eight objects and provenance ledger; local withdrawal/expiry tests pass. The Ansible runtime reconverge interrupted a W1 container, then the same generation/container and private terminal were restored without reset. No destructive teardown or live-provider acceptance is claimed. |
| UBUNTU private | [U.04 final build](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u04-native-web-final.json), [six services](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u04-private-services.json), [two workspaces](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u04-private-workspaces.json), [browser form repair](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u05-browser-form-repair.json), [reviewed reset](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u04-browser-reset-stage.json) | Six private services, A/B terminals, exact isolation/cross-owner denials, one confirmed B reset and A's reviewed TUI staging passed. Native Chromium form POST initially failed 403 with `Origin: null`; scoped gateway repair passed real browser grant and installed SDK reading for A, while B remained ungranted. U.03 now covers the fake capture/ordinary stop/copy. The updated-release and live maintenance evidence is linked below. |
| MAC / EDGE + UBUNTU | [Public activation](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u05-public-activation-proposal.md), [browser acceptance](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u05-browser-acceptance.json), [activation checks](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u05-public-activation.json), [runtime repairs](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u05-runtime-repairs.json) | U.05 functional edge acceptance passes: four exact proxied routes, HTTPS redirect, protected Ubuntu ingress, three real PIN dashboards, 25/25 authenticated/negative HTTP and WebSocket probes, and real browser account-disable closing the current WebSocket in 0.506 seconds. Old JWTs returned 403. Connector boot enablement remains off, no direct 80/443 listener exists. At that checkpoint the second alias was disabled; the owner-authorized full-roster restoration and actual reconciliation are recorded below. Initial redirect-field, wrong-IdP, form-Origin and HTTP/2 Unix-WebSocket failures and scoped repairs remain recorded. Explicit expired-assertion probing is deferred. |
| MAC operator / UBUNTU | [Updated release](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u07-updated-release.json) | Exact native builds/image, tested audited grants, eleven active accounts, seven grants, real two-user browser/data and role isolation. Normal SSO renewal resolved stale application tokens; fresh admin PIN unavailable. |
| UBUNTU / OpenRouter | [Live functional smoke](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u06-live-functional-smoke.json) | Owner's later US$50 shared allocation supersedes the original US$1 proposal. Eleven requests settled at US$0.003119, actual pinned route and correlated capture. Model handle failure, local recovery, denial and limited guide proof remain explicit. |
| MAC / UBUNTU | [Live maintenance/archive](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u07-live-maintenance.json), [operator handoff](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/ubuntu-operator-handoff-20260925.md) | Ordinary restart/convergence preserves the same allocation, accounting, files and grants. Retained archives/provenance have independently verified private Mac copies. Fresh admin acceptance and U.G remain unchecked. |

Publish only sanitized observations and hashes. Raw preflight output, host
addresses, UUIDs, inventory, roster and credentials belong in the ignored
operator directory or encrypted operator storage. Logs from synthetic local
checks may be retained under this evidence directory after review.

## Ubuntu climate release on October 31, 2026

Four cumulative two-product jobs promoted eight Ottawa-area AAFC drought and soil-moisture rasters (236,795 bytes) to the `climate` release. All seven workspaces had the read-only grant and retained the original `demo-climate` grant. Release SHA-256 was `01820c04781a72b9d3dd22492b8e2dafbb033dcc685b38eee41ad80f879f00a5`. The source catalogue described 35 climate products (21 Agroclimate, 14 NASDI). Fourteen locally prepared jobs covered the remaining 27. Their interval-aware importer, approval, promotion and updated workspace grants required a subsequent Ubuntu run. Raw sources and conversion reports stayed private. [Release evidence](evaluations/web-demo/u08-aafc-climate-partial-release.json) · [Dated deployment record and remaining steps](https://github.com/STRK-Solutions/Feather-Mesh/blob/08d121c55419cfcf5ce01d5d8b7c1a7fcc0873ee/docs/evaluations/web-demo/u09-ubuntu-climate-deployment-status.md)

## CALMS local validation on November 14, 2026

A Mac run converted six pinned source ZIPs (30 members) to single-band EPSG:4326 GeoTIFFs. The six product families retained nodata, value domains, Ottawa-area bounds and distinct week-44 or 2006–2025 climatology intervals. The disposable local manifest, SDK integrity checks, known Rasterio windows and loopback STAC search passed. The production pipeline refused admission before fetching because free disk was below its 20 GiB floor. Three Ubuntu job templates still require a current parent digest, candidate approval, promotion and grants. [Scientific hashes and reader results](evaluations/web-demo/calms-week44-mac-real-source-readers.json) · [Dated local record](https://github.com/STRK-Solutions/Feather-Mesh/blob/08d121c55419cfcf5ce01d5d8b7c1a7fcc0873ee/docs/evaluations/web-demo/calms-week44-local-evidence.md)

## Documentation portal on December 9, 2026

The operator installed the verified main-branch documentation artifact and restarted the gateway. All six service health checks passed afterward. The five other service processes and the running container were preserved. The controller still reported one running workspace and six stopped. [Initial main build](https://github.com/STRK-Solutions/Feather-Mesh/actions/runs/48393756703) · [Implementation](https://github.com/STRK-Solutions/Feather-Mesh/pull/76)

The bundle included 29 canonical guides and four downloads. The build checked rendered links, fragments and the per-file inventory. Chromium tested dashboard navigation, the Ottawa deep link, SDK search, the PDF and mobile navigation through the real gateway handler with a synthetic stopped-workspace participant. On the live portal, signed-out requests for the docs home, SDK page and PDF each returned a Cloudflare Access challenge. The publisher verified the artifact and file hashes on Ubuntu. Developers select each release explicitly over SSH. [Documentation and operator commands](../demo_site/README.md)

The participant confirmed opening the live portal with a stopped workspace, searching for **Polars**, and opening the Python SDK guide. A change confined to two canonical Markdown files outside `demo_site/` triggered a new build. A maintainer also requested a full rebuild of the same `ab2a9f6` revision. The operator deployed both artifacts in order. The gateway identity read and verified all 88 installed files, including the updated guide and search index. Concurrent publication, interrupted transfer, rollback and resume passed in a separate temporary release store on Ubuntu. [Documentation push](https://github.com/STRK-Solutions/Feather-Mesh/actions/runs/48395048806) · [Manual rebuild](https://github.com/STRK-Solutions/Feather-Mesh/actions/runs/48395099598)

## Open and deferred delivery gates

| Gate | Recorded outcome or evidence still needed |
| --- | --- |
| U.01–U.06 | Bounded Ubuntu setup, dataset grants, browser actions, capture and hosted requests have dated results above. One model proposal failed and required a fresh manual review. |
| U.07 and U.G | Operator handoff and maintenance have receipts. October login recovery supplied owner confirmation. A fresh complete admin walkthrough remains open for the final functional gate. |
| W2–W10 extended checks | Ten-user load, unattended boot recovery, clean host recreation, broader failure drills, a new held-out model benchmark and a full guided curriculum remain separate from the two-participant browser demonstration. |
| Shelved | Cloud compute and R2 deployment/archival are outside the Ubuntu milestone. Research archives still require the verified private Mac copy. |

The original workplan records scope decisions, dependencies, historical input approvals and the W0–W10 task IDs. The September takeover and the shelved cloud proposal preserve the original failed attempts and scope decisions. [Takeover record](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/ubuntu-functional-progress.md) · [Cloud and archive proposal](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/cloud-archive-proposal.md) · [Historical milestone ledger](https://github.com/STRK-Solutions/Feather-Mesh/blob/08d121c55419cfcf5ce01d5d8b7c1a7fcc0873ee/docs/ubuntu_web_dev_demo_workplan.md)
