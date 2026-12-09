# Feather Mesh assistant harness target

**Status:** Implementation target. Acceptance requires the evidence described below.

The harness should let a researcher **find, evaluate, and use a registered dataset**, and let a producer **publish, verify, and withdraw a version**, through one continuous conversation. A user can complete either workflow without knowing FEAM command syntax, copying an internal handle, or re-entering a choice they already made. At the end, they can tell exactly which data was involved, what Feather Mesh verified, and what changed.

The scope covers registered Feather Mesh products and locally selected publication drafts. The supported scientific formats are Parquet tables and GeoTIFF rasters. DeepSeek V4.1 Flash interprets intent, chooses among typed tools, explains evidence, and asks questions. Feather Mesh owns project state, data access, validation, execution, and receipts.

## User workflows

| Goal | Required behavior |
| --- | --- |
| Find the right data | Search across configured peers by scientific question or catalog filters. Explain why each candidate matched. Show which peers were checked, which were unavailable, and whether the results cover the whole project. Distinguish a complete search with no matches from an incomplete search. |
| Judge whether products fit a task | Compare exact versions side by side using available evidence about variables, units, spatial and temporal coverage, resolution, quality, usage policy, lineage, and producer-stated limitations. Identify mismatches that affect the proposed use. Distinguish producer declarations, locally observed facts, and the assistant’s interpretation. |
| Inspect and use a product | Resolve the selected version for direct access. For Parquet, inspect schema and types and perform bounded projections, filters, counts, and simple aggregates. For GeoTIFF, inspect bands, coordinate system, extent, resolution, and a bounded window. Offer a reproducible Polars or Rasterio example using verified fields or bands. Show whether the example was generated or successfully checked against the selected data. |
| Stage and verify a copy | Carry the selected version into a local destination picker. Show the inventory, estimated size, destination, and overwrite implications before confirmation. Recheck relevant state at execution and return the receipt. Answer later questions about the copy from that receipt. |
| Publish a version | Start from locally selected assets or an existing draft. For an update, compare against the prior version. Derive observable facts such as schema or raster dimensions locally, identify missing scientific or policy facts, and ask the producer for them. Validate the complete draft and show the proposed manifest and inventory changes. After confirmation, report the committed version and manifest revision. |
| Withdraw or reconcile an operation | Show the exact version, owning namespace, and effect on discovery before withdrawal. For interrupted operations, inspect authoritative local state and report whether the operation committed, failed, or remains unresolved. Preserve the user’s selections through recovery. |
| Learn the interface | Guided mode walks the user through supported workflows, answers questions about the current step, and advances when the application observes the expected action. Commands, field names, and local selections render exactly as the user should see them. The user can leave the guide and continue ordinary work with their project selections intact. |

## Session state and authority

Feather Mesh keeps the active project, candidate set, selected products and versions, current draft, and pending review in structured session state. DeepSeek can interpret “compare those two” or “stage the observations” from that state even after earlier chat turns are dropped. When two products fit the reference, the user sees a choice by product name and version. Internal handles stay internal. After a project change, old selections cannot authorize work in the new project.

Routine catalog reads can proceed within project permissions. Local data inspection follows the applicable access and disclosure policy. Publication, staging, overwrite, and withdrawal require a review tied to the exact operation. A changed destination, inventory, or manifest revision invalidates the affected review. The harness keeps the rest of the task intact and explains what needs a fresh decision.

## Scientific evidence

A comparison should let the user distinguish “the manifest declares daily accumulated precipitation,” “local inspection found a numeric column named `precip`,” and “the unit is undocumented.” If a question requires a local read, the assistant can request the appropriate bounded operation and explain what it would inspect. If the available evidence cannot establish comparability, the answer identifies the missing fact. General-purpose shell execution, arbitrary Python execution, and open-ended statistical modelling are outside this scope.

## Disclosure and local display

The disclosure policy operates on typed fields. Product references, units such as `mm/day`, and tutorial syntax such as `/description` remain usable. Private paths, credentials, and restricted content stay local. The TUI renders a destination path or an exact command from trusted local state when the user needs to see it. If policy withholds evidence from DeepSeek, the assistant can say “the description is available locally” without treating the field as empty. The user can distinguish missing metadata, restricted metadata, and a fact that has yet to be checked.

## Continuity and recovery

If DeepSeek times out, the budget is exhausted, or the user cancels, the TUI retains completed local results, selected versions, and drafts. The user can continue manually or resume with the assistant. Operation status comes from the local service or receipt, including when inference stops between confirmation and the final explanation.

## Acceptance

Demonstrate the following outcomes through the actual hosted browser harness. Record deterministic local tests and hosted results separately so each claim identifies the environment in which it was observed.

1. **Consumer completion.** A researcher asks a scientific question, finds and compares candidates, chooses exact versions, runs a supported local inspection, and obtains a working example or verified staged copy. They can ask a follow-up using an ordinary reference such as “the second dataset.”
2. **Producer completion.** A producer prepares an update, sees what changed, supplies missing facts, corrects a validation error, publishes after review, and verifies what a consumer can discover. They can subsequently withdraw the selected version and verify its resulting catalog state.
3. **Failure and recovery.** Missing metadata, an unavailable peer, an ambiguous selection, a stale review, a denied write, an interrupted operation, and unavailable inference each lead to the correct observable state and a usable continuation.
4. **Evidence and privacy.** Scientific claims can be traced to a manifest, local inspection, or calculation. User-visible commands and units remain intact. Captured outbound requests demonstrate that restricted fields stayed local. Every claimed mutation agrees with the authoritative manifest or receipt.
5. **Repeatability.** Held-out tasks cover discovery, comparison, inspection, staging, publication, withdrawal, and recovery across both supported formats. Results report each workflow separately, alongside end-to-end latency, model requests, cost, and human interventions.

The consumer endpoint is a defensible answer to “Can I use this data for my question?” and a reproducible local result. The producer endpoint is a verified publication and a discoverable version whose contents, provenance, and limitations the producer has reviewed.
