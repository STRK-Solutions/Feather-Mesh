# AAFC source-product catalogue

This directory describes the *shapes* of Agriculture and Agri-Food Canada
(AAFC) products that the web demo may later prepare.  It is deliberately not a
provider release and none of these files is a `serving/manifest.json`.

The distinction matters:

| File type | Purpose | May name a real mounted asset? |
| --- | --- | --- |
| Source-product catalogue (this directory) | Stable product families, categories, cadence variants, semantics, and source documentation | No |
| FEAM `serving/manifest.json` | The exact, validated versioned asset inventory a participant can resolve | Yes |

Creating a catalogue entry never downloads, converts, publishes, mounts, or
grants access to data.  To add a real demo example, create a bounded pipeline
job that references the catalogue ID, prepare a derivative privately, validate
it through FEAM, and obtain the required candidate-hash approval.  The
pipeline—not a hand-edited JSON file—then creates the authoritative serving
manifest.

## Files

- `catalogue.json` is the root index and records cross-suite semantic concepts.
- `catalogue.json` also assigns suites to two publication peers: `climate`
  contains Agroclimate and NASDI; `earth-observation` contains CALMS.
- `agroclimate.manifest.json`, `nasdi.manifest.json`, and
  `calms.manifest.json` are the three source-suite catalogues.
- `subset-selection.json` locks one exact direct GeoTIFF for every Agroclimate
  and NASDI product, plus the common bounded publication profile.
- `calms-subset-selection.json` locks the six 2026 Week-44 CALMS ZIP archives,
  every member hash/size, scientific value domains and the same Ottawa profile.
- `build_subset_jobs.py` verifies a private source intake against the locked
  sizes and SHA-256 values, then emits the closed pipeline jobs in batches of
  at most two products.
- `build_calms_jobs.py` performs the same private-intake verification and emits
  three importer-version-3 `earth-observation` archive jobs.
- `validate_catalogue.py` checks the repository-owned structural invariants
  using only Python's standard library.

Run the validation from the repository root:

```bash
python3 web_demo/catalogue/aafc/validate_catalogue.py
```

The selected national inputs total 41.69 MiB and are transient pipeline
inputs, not demo assets. The 35 publishable outputs are Ottawa-area
`[-76, 45, -75, 46]` WGS84 rasters capped at 512×512 cells. To build jobs from
an already acquired private intake whose filenames equal the selection's
`source_id` values:

```bash
python3 web_demo/catalogue/aafc/build_subset_jobs.py \
  --selection web_demo/catalogue/aafc/subset-selection.json \
  --input-dir /private/intake/aafc \
  --output-dir /private/jobs/aafc-subsets
```

The generated jobs and source intake stay private. On the Ubuntu web-demo
host, process the climate jobs sequentially. The generator deliberately leaves each
`parent_digest` empty because later release digests do not exist yet; before
each submission, the operator must bind that job to the then-current approved
release digest, then review and promote its candidate. A local
direct-converter run is useful for development, but it is not evidence that
the Ubuntu pipeline or promotion gate passed.

To resume the current live `climate` release, exclude its eight already
published product versions. This produces 14 templates containing only the 27
remaining interval products:

```bash
python3 web_demo/catalogue/aafc/build_subset_jobs.py \
  --selection web_demo/catalogue/aafc/subset-selection.json \
  --input-dir /private/intake/aafc \
  --output-dir /private/jobs/aafc-interval-subsets \
  --exclude-product-id blended-drought-indicator-long-term \
  --exclude-product-id blended-drought-indicator-short-term \
  --exclude-product-id difference-from-normal-soil-moisture \
  --exclude-product-id moisture-anomaly-index \
  --exclude-product-id palmer-hydrological-drought-index \
  --exclude-product-id palmer-modified-drought-index \
  --exclude-product-id percent-of-normal-soil-moisture \
  --exclude-product-id total-soil-moisture
```

The exclusion is only a resume aid: it rejects unknown or repeated IDs and
does not withdraw or overwrite anything in the current release.

The generated climate jobs use the `climate` bundle and namespace. CALMS uses
the separate `earth-observation` bundle and namespace; a pipeline job must never
mix products from the two peers. Build the three CALMS templates from private
archives named by their `source_id` values:

```bash
python3 web_demo/catalogue/aafc/build_calms_jobs.py \
  --selection web_demo/catalogue/aafc/calms-subset-selection.json \
  --input-dir /private/intake/calms-week44 \
  --output-dir /private/jobs/calms-week44
```

The repository copy under `jobs/calms-week44/` is a reviewed template set. Its
empty `parent_digest` fields are not permission to enqueue all three unchanged.
Bind job 1 to the current `earth-observation` digest (or empty only when no
release exists), then bind jobs 2 and 3 to each newly promoted predecessor.
Review and approve each exact complete candidate separately.

To browse it in the local Feather Mesh TUI, run from `feather-mesh/` with an
existing FEAM project root:

```bash
cargo run -p mesh_cli --features tui -- tui \
  --project /absolute/path/to/client-project \
  --agent off \
  --source-catalogue ../web_demo/catalogue/aafc/catalogue.json
```

The TUI opens the `Sources` tab. Arrow keys or `j`/`k` select an entry, and
`PgUp`/`PgDn` scroll its details. This is still descriptive browsing only.

## Adding a product later

1. Add the product under the appropriate `categories[].products[]` list with a
   stable lowercase `id`.
2. Give it an honest `publication_readiness` value.  `requires_archive_unpack`
   is a source-preparation requirement; it is not permission to publish an
   archive as a GeoTIFF.
3. Add a cadence variant when the product has independently meaningful monthly,
   weekly, or other temporal forms.
4. Add a cross-suite semantic concept only when it genuinely identifies the
   same scientific measure.  It is a relationship, never a parent-child
   publication relationship.
5. Update the expected counts in `validate_catalogue.py` when the
   specification itself changes, then run the validator.

The supplied data-product specifications remain the source for product
definitions.  Catalogue metadata purposely does not invent an authoritative
release version, checksum, observation time, spatial bounds, or asset path.

## October 2026 direct GeoTIFF selection

The initial private acquisition selected three exact AAFC sources. The candidate processing profile clips to the approved Ottawa bounds, preserves nodata, limits published dimensions to 512×512, and requires FEAM validation and scientific interval review before exact-hash approval. Input approval, candidate promotion and participant grant are separate operator actions.

| Product ID | Exact source | Private intake SHA-256 | Bytes | Scientific time | Published semantics |
| --- | --- | --- | ---: | --- | --- |
| `aafc-spi-30d` | [SPI 30-day, 2026-10-19](https://agriculture.canada.ca/atlas/data_donnees/agClimate/data_donnees/tif/spi/30/spi_30_20261019.tif) | `335be1d814c841ab94d34e0eb683eef29b4e67dc2f1ba90e12d7b36c7a3c13f2` | 340,277 | 30-day interval ending 2026-10-19; the exact UTC bounds are confirmed during operator review from the AAFC period definition. | Standardized Precipitation Index; dimensionless standard deviations relative to the long-term mean. |
| `nasdi-monthly-precipitation` | [NASDI accumulated precipitation, 2026-09](https://agriculture.canada.ca/atlas/data_donnees/nasdi/data_donnees/monthly/accumulated_precipitation/nasdi_pcp_mm_202609.tif) | `32a5afac16739fc97d350a94ecbd5aafaadd145346af84e3af5970dff4bca196` | 3,529,633 | 2026-09-01 through 2026-09-30 UTC, pending source-tag confirmation during conversion review. | Accumulated precipitation, millimetres. |
| `nasdi-weekly-precipitation` | [NASDI accumulated precipitation, 2026-W42](https://agriculture.canada.ca/atlas/data_donnees/nasdi/data_donnees/weekly/accumulated_precipitation/nasdi_pcp_mm_2026W42.tif) | `6c95e8d7959cb7252e80aa66cff44fbf214cd613af1777ac0c2e521840899cfa` | 3,634,851 | ISO week 42, 2026: 2026-10-12 through 2026-10-18 UTC, pending source-tag confirmation during conversion review. | Accumulated precipitation, millimetres. |

All three sources use the [Open Government Licence – Canada](https://open.canada.ca/en/open-government-licence-canada) and attribute Agriculture and Agri-Food Canada. The SPI specification describes a 30-day period code as the thirty days prior to the raster date; it must remain an interval rather than be labelled as an instantaneous measurement.

[Acquisition, validation limits and release sequencing](https://github.com/STRK-Solutions/Feather-Mesh/blob/08d121c55419cfcf5ce01d5d8b7c1a7fcc0873ee/docs/evaluations/web-demo/w4-stage1-aafc-source-proposal.md)
