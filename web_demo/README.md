# Feather Mesh web demo

The participant portal opens an Ubuntu terminal running FEAM. Use a participant account with the approved `demo-climate` release. The walkthrough is source-checked against the gateway and FEAM code. Dated browser records cover the native read and reviewed copy separately. Rehearse in the intended presenter workspace before the talk. [Browser evidence and delivery status](../docs/ubuntu_web_dev_demo_acceptance.md)

## Ottawa climate walkthrough

**What was the high temperature at Ottawa airport on January 1, 2023, and how can another researcher check which dataset produced it?**

1. Sign in at the [participant portal](https://feam.613202690.xyz). Choose **Start** if the workspace is stopped. A successful start returns the browser to the dashboard, which refreshes while readiness is pending. Choose **Open assisted FEAM** when it appears. [Gateway navigation tests](internal/gateway/navigation_test.go)
2. In Catalog press `/`, enter `ottawa-daily`, and open the result at version `v2023`. Point out the provider namespace `demo-climate`, the version and the registered observations asset. The optional **Sources** tab describes upstream product families. Only registered versions in Catalog resolve through the participant's grant. [AAFC catalogue](catalogue/aafc/README.md)
3. Open **Open assisted FEAM** in a second tab for the same workspace. Keep the first tab in the TUI. In the second, press `q` to leave FEAM, then type `python3` at the Bash prompt. Run this in Python. [Terminal launcher](../infra/demo/images/terminal/launcher.sh) · [Source query](importers/verify_bundle.py)

```python
import hashlib
import json
from pathlib import Path

import polars as pl
from feam import Project

project = Project.open("/workspace/demo/client with spaces")
reference = "product://demo-climate/ottawa-daily"
version = "v2023"
daily = project.scan_table(reference, version=version)
result = daily.filter(pl.col("date") == pl.date(2023, 1, 1)).select("date", "maximum_temperature").collect()
print(reference, version, result, sep="\n")
```

The expected daily maximum is **3.2 °C**. This query reads the provider's published table in place. The September 25 Ubuntu browser check used the installed SDK and verified 365 rows against the source. [Browser read](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u02-browser-grant.json) · [Recorded values](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/w4-mac-real-source-readers.json)

4. For a private batch input, use a **fresh** absolute output name. In Python set `out = Path("/workspace/ottawa-capstone.parquet")` and `receipt = Path(str(out) + ".feam-receipt.json")`. Check `assert not out.exists() and not receipt.exists()`. If either exists, choose another name in both terminals. Enter the following command in the first tab's TUI.

```text
:stage product://demo-climate/ottawa-daily v2023 /workspace/ottawa-capstone.parquet
```

Press `n` at the review and repeat the absence check in Python. Re-enter the same TUI command, review the destination and version, then press `y`. After FEAM reports completion, compare the query identity, the staged bytes and the adjacent receipt in the existing Python session.

```python
record = json.loads(receipt.read_text())
digest = hashlib.sha256(out.read_bytes()).hexdigest()
assert (record["reference"], record["version"]) == (reference, version)
assert digest == record["assets"][0]["sha256"]
print(record["reference"], record["version"], record["manifest_revision"], digest)
```

The September reviewed copy produced 8,764 bytes with SHA-256 `0d95da831ec907acf40967b97e0ce5b75f72c1ddaf5ec2991e2de9ace2d93a3c`. The digest identifies the input after copying. The portal and catalog can be demonstrated without issuing a model request. Where a hosted run is authorized, use the assistant for discovery and keep scientific verification in the reader. [Recorded staging result](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/web-demo/u04-browser-reset-stage.json)

## Developer validation

From the repository root create the locked validation environment and run the schema checks:

```bash
python3.13 -m venv /tmp/feam-web-checks
/tmp/feam-web-checks/bin/python -m pip install -r infra/demo/requirements-dev.lock
/tmp/feam-web-checks/bin/python web_demo/validate.py settings infra/demo/examples/settings.json
/tmp/feam-web-checks/bin/python -m unittest discover -s web_demo/tests -v
```

From `web_demo/` use the Go version in `go.mod` to run:

```bash
go test -race ./...
go vet ./...
go build -trimpath ./cmd/...
```

The Go checks exercise local Unix and loopback sockets, authenticated IPC, fake broker streams and negative authorizations. The six private services each own their state and expose bounded operations. Use the [web contract](../docs/ubuntu_web_dev_demo_contract.md) for their interfaces, the [operator guide](../infra/demo/README.md) for preflight and isolated terminal diagnostics, and [identity](IDENTITY.md), [broker](BROKER.md), [collector](COLLECTOR.md), [pipeline](PIPELINE.md) and [workspace recovery](RECOVERY.md) for the individual workflows.
