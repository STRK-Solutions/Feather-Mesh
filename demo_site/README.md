# Build and publish the Feam documentation

Participants open **Documentation** on the Feam dashboard or bookmark `/docs/`. The gateway uses the portal’s existing sign-in and serves the current release while a workspace is stopped.

## Edit and preview

Edit the canonical guide in the repository. The [publication inventory](publication.json) maps sources to stable portal URLs. Add new guides, downloads and deliberate exclusions there. Keep a guide’s URL when moving its source. Build from the repository root with Python 3.11 or newer.

```sh
python3 -m venv .venv-docs
.venv-docs/bin/python -m pip install -r demo_site/requirements.txt
.venv-docs/bin/python demo_site/build.py
.venv-docs/bin/python -m unittest discover -s demo_site -p 'test_*.py'
```

For a local preview at the real prefix, create a temporary directory, link the generated directory under the name `docs`, and serve the parent.

```sh
preview=$(mktemp -d)
ln -s "$PWD/demo_site/site" "$preview/docs"
.venv-docs/bin/python -m http.server 8000 --bind 127.0.0.1 --directory "$preview"
```

Open `http://127.0.0.1:8000/docs/`. Each bundle includes a per-source coverage report, file hashes, local theme assets, a search index and the source revision in the footer. Current guides and project downloads are available on the portal. Pinned historical evidence and code references retain their GitHub destinations.

## When a build runs

Documentation changes in a PR produce a preview. A documentation push to `main` builds the release candidate. A code-only push skips it. To rebuild the current commit, select **Actions → Documentation site → Run workflow → main**, or run `gh workflow run docs-site.yml --ref main`. Actions uploads `feather-mesh-doc-site` for 14 days. The live site changes only when a developer or agent deploys a successful build.

## Deploy an Actions run

Once per host, the operator installs the [publisher playbook](../infra/demo/ansible/docs.yml) with the private Ubuntu inventory and rolls out the gateway through the [service provisioning procedure](../infra/demo/PROVISIONING.md). The gateway reads `/opt/feam/docs/current/site`. The system account `feam-docs` owns that dedicated store. CI requires no host credentials.

An authorized operator with GitHub read access and SSH access to the demo runs the following from the repo root. The private target JSON contains `host`, `user` and `identity_file`. Use the `feam-deploy` login with its dedicated key and a previously verified host key. `--known-hosts FILE` can select an explicit pinned host file.

```sh
python3 demo_site/deploy.py --ssh-target "$TARGET_JSON" install "$ACTIONS_RUN_ID"
python3 demo_site/deploy.py --ssh-target "$TARGET_JSON" status
```

The command verifies the workflow, branch, event, source revision and GitHub artifact digest, transfers the bundle over SSH, then verifies its inventory on Ubuntu. Installation switches the release atomically. A duplicate deployment is safe. An older run, interrupted transfer or unavailable host leaves the active site in place. Retry the same command when connectivity returns, or dispatch a fresh build if the artifact has expired.

To restore the prior release, run the same command with `rollback` in place of `install "$ACTIONS_RUN_ID"`. This holds promotion. Run `resume` and install a newer successful build after the correction. Existing immutable releases remain under `/opt/feam/docs/releases/`. Read the active and previous release IDs with `status` before any operator-directed storage cleanup.
