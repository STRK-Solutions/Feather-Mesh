//! Structured task state survives chat compaction and inference failure.
use mesh_core::services::{
    catalog_service::CatalogEntry,
    scientific::{Inspection, ProductSelection},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum LocalAction {
    Stage {
        selection: ProductSelection,
    },
    Withdraw {
        selection: ProductSelection,
    },
    Inspect {
        selection: ProductSelection,
        inspection: Inspection,
    },
    ChooseDraft {
        kind: String,
    },
    ReviewDraft,
    Recover,
}
#[derive(Debug, Default, Clone, Serialize)]
pub struct TaskState {
    pub candidates: Vec<CatalogEntry>,
    pub selected: Vec<ProductSelection>,
    pub coverage: Value,
    pub results: Vec<Value>,
}
impl TaskState {
    pub fn remember(&mut self, result: Value) {
        if self.results.len() == 16 {
            self.results.remove(0);
        }
        // Preserve bounded evidence, not arbitrary provider text or filesystem data.
        if result.to_string().len() <= 65536 {
            self.results.push(result);
        } else {
            self.results.push(json!({"operation_id":result["operation_id"],"state":result["state"],"reference":result["reference"],"version":result["version"],"availability":"available_locally","scope":"full local evidence exceeds assistant context bound"}));
        }
    }
    pub fn summary(&self) -> Value {
        let mut results = Vec::new();
        for result in self.results.iter().rev().take(4) {
            let mut summary = serde_json::Map::new();
            for key in [
                "operation_id",
                "state",
                "status",
                "source",
                "reference",
                "version",
                "manifest_revision",
                "error_kind",
                "missing_fields",
                "availability",
                "scope",
            ] {
                if let Some(value) = result.get(key) {
                    summary.insert(key.into(), value.clone());
                }
            }
            if let Some(inner) = result.get("result").filter(|v| v.is_object()) {
                let mut receipt = serde_json::Map::new();
                for key in [
                    "reference",
                    "version",
                    "manifest_revision",
                    "verification",
                    "copied_at",
                ] {
                    if let Some(value) = inner.get(key) {
                        receipt.insert(key.into(), value.clone());
                    }
                }
                if let Some(assets) = inner.get("assets").and_then(Value::as_array) {
                    receipt.insert("asset_count".into(), json!(assets.len()));
                }
                summary.insert("result".into(), Value::Object(receipt));
            }
            summary.insert(
                "scope".into(),
                json!("full evidence retained locally; operation.status returns retained outcomes"),
            );
            results.push(Value::Object(summary));
        }
        results.reverse();
        json!({"candidates":self.candidates.iter().take(20).enumerate().map(|(i,c)|json!({"position":i+1,"name":c.name,"reference":c.reference,"version":c.version,"manifest_revision":c.manifest_revision})).collect::<Vec<_>>(),"candidate_count":self.candidates.len(),"truncated":self.candidates.len()>20,"selected":self.selected,"coverage":self.coverage,"completed_results":results})
    }
}

pub fn schemas() -> Vec<crate::provider::ToolSchema> {
    let object = |properties: Value, required: Vec<&str>| json!({"type":"object","properties":properties,"required":required,"additionalProperties":false});
    let selection = object(
        json!({"reference":{"type":"string"},"version":{"type":"string"}}),
        vec!["reference", "version"],
    );
    let selections = json!({"type":"array","minItems":1,"maxItems":4,"items":selection});
    let inspection = json!({"oneOf":[
        object(json!({"operation":{"const":"schema"}}),vec!["operation"]),
        object(json!({"operation":{"const":"table"},"columns":{"type":"array","maxItems":32,"items":{"type":"string"}},"filter":object(json!({"column":{"type":"string"},"op":{"enum":["eq","ne","lt","le","gt","ge"]},"value":{"type":["string","number","boolean","null"]}}),vec!["column","op","value"]),"aggregate":{"enum":["count","sum","mean","min","max"]},"aggregate_column":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":100}}),vec!["operation","columns","limit"]),
        object(json!({"operation":{"const":"raster"},"asset":{"type":"string"},"band":{"type":"integer","minimum":1},"x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1}}),vec!["operation","asset","band","x","y","width","height"])
    ]});
    [
        ("session.select","Select exact versions from the current candidates. Interpret ordinary references using structured candidate positions, names and versions. If ambiguous, ask a choice by display name and version; never guess latest.",object(json!({"selections":selections}),vec!["selections"])),
        ("product.compare","Compare two to four exact selected versions using manifest evidence. Reports declarations and differences, not a claim of scientific comparability. Select first; omit selections to reuse current choices.",object(json!({"selections":selections}),vec![])),
        ("data.inspect","Request a local consent screen for a bounded schema read, Parquet filter/projection/count/aggregate, or GeoTIFF window on the single selected version. Results stay local unless field policy permits disclosure. Never executes arbitrary code.",object(json!({"inspection":inspection}),vec!["inspection"])),
        ("product.example","Generate a reproducible Polars or Rasterio example for the single selected version with verified field or band names. Private project paths render locally; generated code is labelled unexecuted.",object(json!({}),vec![])),
        ("workflow.stage","Open the local destination picker for the single selected exact version. The UI retains the version; no path or internal handle is needed from the user. Copy and overwrite require a later exact review.",object(json!({}),vec![])),
        ("workflow.withdraw","Open the local reason picker and withdrawal review for the selected exact version. No write occurs from this tool.",object(json!({}),vec![])),
        ("publication.start","Open local asset/draft selection, or continue the current draft. For updates select the previous exact version first. The application inspects assets locally; ask for unknown scientific/policy facts.",object(json!({"kind":{"enum":["table","raster"]}}),vec!["kind"])),
        ("publication.review","Request local validation of the current draft and a publication review. Missing or invalid facts leave the draft intact for correction. Never publishes without user confirmation.",object(json!({}),vec![])),
        ("operation.status","Read retained authoritative outcomes and receipts. With recover=true request local journal reconciliation without replaying writes.",object(json!({"recover":{"type":"boolean"}}),vec![])),
    ].into_iter().map(|(name,description,parameters)| crate::provider::ToolSchema{name:name.into(),description:description.into(),parameters}).collect()
}
