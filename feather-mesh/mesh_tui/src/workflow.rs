//! Local input continuations. Paths and confirmation never enter model arguments.
use super::*;
use mesh_core::services::scientific::ProductSelection;
use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub(super) enum LocalPrompt {
    Stage(ProductSelection),
    Overwrite(ProductSelection, PathBuf),
    Withdraw(ProductSelection),
    DraftPath(String),
    DraftField {
        pointer: String,
        label: String,
        json: bool,
    },
}
impl LocalPrompt {
    pub fn label(&self) -> String {
        match self {
            Self::Stage(s) => format!("Destination for {} {} (local path)", s.reference, s.version),
            Self::Overwrite(_, p) => {
                format!("{} exists. Replace after review? yes/no", p.display())
            }
            Self::Withdraw(s) => format!("Reason to withdraw {} {}", s.reference, s.version),
            Self::DraftPath(kind) => format!(
                "Choose {kind} draft JSON or exact asset paths separated by ; (relative to serving directory)"
            ),
            Self::DraftField { label, .. } => label.clone(),
        }
    }
}
impl App {
    fn local_prompt(&mut self, prompt: LocalPrompt) {
        self.input = InputMode::Local {
            prompt,
            value: String::new(),
        };
    }
    pub(super) fn handle_local_input(&mut self, key: KeyCode) -> bool {
        let InputMode::Local { prompt, value } = &mut self.input else {
            return false;
        };
        match key {
            KeyCode::Esc => {
                self.input = InputMode::None;
                self.status = "Local input cancelled; selected versions and draft retained.".into();
            }
            KeyCode::Backspace => {
                value.pop();
            }
            KeyCode::Char(c) if value.len() < 16384 => value.push(c),
            KeyCode::Enter => {
                let prompt = prompt.clone();
                let value = std::mem::take(value);
                self.input = InputMode::None;
                if let Err(e) = self.submit_local(prompt.clone(), value) {
                    self.status = e;
                    self.local_prompt(prompt);
                }
            }
            _ => (),
        }
        false
    }
    fn submit_local(&mut self, prompt: LocalPrompt, value: String) -> Result<(), String> {
        let root = self.options.project_root.clone();
        match prompt {
            LocalPrompt::Stage(selection) => {
                if value.trim().is_empty() {
                    return Err("Choose a destination".into());
                }
                let path = PathBuf::from(value);
                let path = if path.is_absolute() {
                    path
                } else {
                    root.join(path)
                };
                if path.exists() {
                    self.local_prompt(LocalPrompt::Overwrite(selection, path));
                } else {
                    self.stage_selection(selection, path, false);
                }
            }
            LocalPrompt::Overwrite(s, p) => match value.trim().to_ascii_lowercase().as_str() {
                "yes" => self.stage_selection(s, p, true),
                "no" => self.local_prompt(LocalPrompt::Stage(s)),
                _ => return Err("Enter yes or no; confirmation follows the full review".into()),
            },
            LocalPrompt::Withdraw(s) => {
                if value.trim().is_empty() {
                    return Err("A withdrawal reason is required".into());
                }
                self.withdrawal_choice = Some((s.clone(), value.clone()));
                self.job("Preparing withdrawal; discovery will hide this version, provider bytes remain…",false,move||prepare_withdrawal(root,s.reference,s.version,value).map(|p|CoreUpdate::Review(Review::Withdrawal(Box::new(p)))).map_err(|e|e.to_string()));
            }
            LocalPrompt::DraftPath(kind) => {
                self.publication_baseline = None;
                self.draft_observations = None;
                let project = Project::open(&root).map_err(|e| e.to_string())?;
                let path = PathBuf::from(value.trim());
                let candidate = if path.is_absolute() {
                    path.clone()
                } else {
                    root.join(&path)
                };
                if path.extension().is_some_and(|s| s == "json") {
                    let meta = std::fs::metadata(&candidate).map_err(|e| e.to_string())?;
                    if meta.len() > 65536 {
                        return Err("Draft exceeds 64 KiB".into());
                    }
                    self.draft = Some(
                        serde_json::from_slice(
                            &std::fs::read(candidate).map_err(|e| e.to_string())?,
                        )
                        .map_err(|e| e.to_string())?,
                    );
                } else {
                    let mut draft = controls::draft_template(&kind);
                    draft["namespace"] = json!(project.namespace());
                    #[cfg(feature = "agent-hosted")]
                    if let Ok(h) = self.agent.harness_mut(root.clone())
                        && let Some(s) = h.executor().task.selected.first()
                        && let Ok(prior) = resolve(&project, &s.reference, &s.version, None, false)
                        && prior.namespace == project.namespace()
                    {
                        self.publication_baseline = Some(s.clone());
                        let p = serde_json::to_value(&prior).unwrap();
                        for field in [
                            "product_id",
                            "description",
                            "intended_use",
                            "limitations",
                            "owner_team",
                            "producer",
                            "contact",
                            "usage_policy",
                            "classification",
                            "quality",
                            "lineage",
                        ] {
                            draft[field] = p[field].clone();
                        }
                        draft["name"] = json!(prior.product_id);
                        if let Some(t) = prior.table {
                            draft["table"] = json!({"column_meanings":t.column_meanings,"column_units":t.column_units,"partition_columns":t.partition_columns});
                        }
                        if let Some(r) = prior.raster {
                            draft["raster"] = json!({"datetime":r.datetime,"start_datetime":r.start_datetime,"end_datetime":r.end_datetime,"bbox":r.bbox,"semantics":r.semantics});
                            if r.datetime.is_some() {
                                draft["raster"]
                                    .as_object_mut()
                                    .unwrap()
                                    .remove("start_datetime");
                                draft["raster"]
                                    .as_object_mut()
                                    .unwrap()
                                    .remove("end_datetime");
                            }
                        }
                    }
                    let serving = project.serving_root().map_err(|e| e.to_string())?;
                    let mut assets = Vec::new();
                    for (i, path) in value.split(';').map(str::trim).enumerate() {
                        if path.is_empty() {
                            return Err("Select exact asset paths".into());
                        }
                        let p = PathBuf::from(path);
                        let p = if p.is_absolute() {
                            p.strip_prefix(&serving)
                                .map_err(
                                    |_| "Assets must be inside this project's serving directory",
                                )?
                                .to_path_buf()
                        } else {
                            p
                        };
                        assets.push(json!({"id":format!("data-{i}"),"path":p,"role":"data","media_type":if kind=="table"{"application/vnd.apache.parquet"}else{"image/tiff"}}));
                    }
                    draft["assets"] = json!(assets);
                    self.draft = Some(draft);
                }
                #[cfg(feature = "agent-hosted")]
                if let Some(draft) = &self.draft
                    && let Ok(h) = self.agent.harness_mut(root.clone())
                    && let Some(s) = h.executor().task.selected.first()
                {
                    let reference = format!(
                        "product://{}/{}",
                        draft["namespace"].as_str().unwrap_or_default(),
                        draft["product_id"].as_str().unwrap_or_default()
                    );
                    if s.reference == reference {
                        self.publication_baseline = Some(s.clone());
                    }
                }
                self.sync_draft();
                self.review = Some(Review::DraftAssets(self.draft.clone().unwrap()));
            }
            LocalPrompt::DraftField {
                pointer,
                json: as_json,
                ..
            } => {
                if value.trim().is_empty() {
                    return Err("Supply the fact, or explicitly enter unknown where the publication policy permits it".into());
                }
                let v = if as_json {
                    serde_json::from_str(&value).map_err(|e| format!("Expected JSON: {e}"))?
                } else {
                    json!(value)
                };
                let draft = self.draft.as_mut().ok_or("No current draft")?;
                // JSON pointer is application constructed, never provider-selected filesystem state.
                let (parent, key) = pointer.rsplit_once('/').ok_or("Invalid field")?;
                let key = key.replace("~1", "/").replace("~0", "~");
                draft
                    .pointer_mut(parent)
                    .and_then(Value::as_object_mut)
                    .ok_or("Missing draft field group")?
                    .insert(key, v);
                self.sync_draft();
                self.next_draft_field();
            }
        }
        Ok(())
    }
    fn stage_selection(&mut self, s: ProductSelection, path: PathBuf, overwrite: bool) {
        let root = self.options.project_root.clone();
        self.stage_choice = Some((s.clone(), path.clone(), overwrite));
        self.job(
            "Checking selected inventory and local destination…",
            false,
            move || {
                prepare_stage(root, s.reference, s.version, path, overwrite)
                    .map(|p| CoreUpdate::Review(Review::Stage(Box::new(p))))
                    .map_err(|e| e.to_string())
            },
        );
    }
    pub(super) fn sync_draft(&mut self) {
        #[cfg(feature = "agent-hosted")]
        if let Some(draft) = self.draft.clone()
            && let Ok(h) = self.agent.harness_mut(self.options.project_root.clone())
        {
            h.executor_mut()
                .register_draft("selected-draft".into(), draft);
        }
    }
    pub(super) fn next_draft_field(&mut self) {
        let Some(d) = &self.draft else {
            return;
        };
        let fields = [
            ("product_id", "Dataset identifier"),
            ("name", "Dataset display name"),
            ("version", "New version"),
            ("description", "Scientific description"),
            ("intended_use", "Intended scientific use"),
            ("limitations", "Producer limitations (or none)"),
            ("owner_team", "Authorized owner team"),
            ("producer", "Producer name (local only)"),
            ("contact", "Contact (local only)"),
            ("usage_policy", "Usage policy"),
            ("classification", "Classification"),
            ("quality", "Quality tier"),
        ];
        for (key, label) in fields {
            if d[key].as_str().is_none_or(|s| s.trim().is_empty()) {
                self.local_prompt(LocalPrompt::DraftField {
                    pointer: format!("/{key}"),
                    label: label.into(),
                    json: false,
                });
                return;
            }
        }
        if d["data_kind"] == "table" {
            if let Some(assets) = self
                .draft_observations
                .as_ref()
                .and_then(|v| v["assets"].as_array())
            {
                for asset in assets {
                    if let Some(cols) = asset["result"]["columns"].as_object() {
                        for col in cols.keys() {
                            for (group, label) in [
                                ("column_meanings", "Scientific meaning"),
                                ("column_units", "Units (or unknown/not_applicable)"),
                            ] {
                                if d["table"][group][col].as_str().is_none_or(|s| s.is_empty()) {
                                    self.local_prompt(LocalPrompt::DraftField {
                                        pointer: format!(
                                            "/table/{group}/{}",
                                            col.replace('~', "~0").replace('/', "~1")
                                        ),
                                        label: format!("{label} for {col}"),
                                        json: false,
                                    });
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        } else {
            for (key, label, as_json) in [
                ("datetime", "Scientific timestamp, RFC3339", false),
                (
                    "bbox",
                    "Scientific WGS84 extent [west,south,east,north]",
                    true,
                ),
                (
                    "semantics",
                    "Scientific band meanings and units, JSON object",
                    true,
                ),
            ] {
                let v = &d["raster"][key];
                if v.is_null()
                    || v.as_str().is_some_and(str::is_empty)
                    || v.as_array().is_some_and(Vec::is_empty)
                    || v.as_object().is_some_and(|m| m.is_empty())
                {
                    if key == "datetime" && d["raster"]["start_datetime"].is_string() {
                        continue;
                    }
                    self.local_prompt(LocalPrompt::DraftField {
                        pointer: format!("/raster/{key}"),
                        label: label.into(),
                        json: as_json,
                    });
                    return;
                }
            }
        }
        self.sync_draft();
        self.review = Some(Review::Inspect(self.draft.clone().unwrap()));
    }
    #[cfg(feature = "agent-hosted")]
    pub(super) fn accept_local_action(&mut self, action: mesh_agent::session::LocalAction) {
        use mesh_agent::session::LocalAction::*;
        match action {
            Stage { selection } => {
                if let Some((chosen, path, overwrite)) = self
                    .stage_choice
                    .clone()
                    .filter(|(s, _, _)| s == &selection)
                {
                    self.stage_selection(chosen, path, overwrite);
                } else {
                    self.local_prompt(LocalPrompt::Stage(selection));
                }
            }
            Withdraw { selection } => {
                if let Some((chosen, reason)) = self
                    .withdrawal_choice
                    .clone()
                    .filter(|(s, _)| s == &selection)
                {
                    if let Err(e) = self.submit_local(LocalPrompt::Withdraw(chosen), reason) {
                        self.status = e;
                    }
                } else {
                    self.local_prompt(LocalPrompt::Withdraw(selection));
                }
            }
            Inspect {
                selection,
                inspection,
            } => {
                self.review = Some(Review::Scientific {
                    selection,
                    inspection,
                })
            }
            ChooseDraft { kind } => self.local_prompt(LocalPrompt::DraftPath(kind)),
            ReviewDraft => {
                if let Some(d) = &self.draft {
                    self.review = Some(Review::Inspect(d.clone()));
                } else {
                    self.status = "Choose publication assets or a draft first.".into();
                }
            }
            Recover => self.recover(),
        }
    }
    pub(super) fn record_evidence(&mut self, value: Value) {
        self.views.catalog.text = Some(serde_json::to_string_pretty(&value).unwrap());
        self.views.catalog.scroll = 0;
        #[cfg(feature = "agent-hosted")]
        {
            if let Ok(h) = self.agent.harness_mut(self.options.project_root.clone()) {
                h.executor_mut().record_local_result(value.clone());
            }
            self.assistant_view.finish(
                format!(
                    "Local evidence:\n{}",
                    serde_json::to_string_pretty(&value).unwrap()
                ),
                self.section == Section::Assistant,
            );
        }
        self.status = value["message"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| {
                "Local evidence retained. Continue manually or ask a follow-up.".into()
            });
    }
}

#[cfg(feature = "agent-hosted")]
pub(super) fn display_tool(tool: &mesh_agent::ToolExecution) -> String {
    use mesh_agent::ToolExecution::*;
    match tool {
        Clarification { question, choices } => format!("{question}\n{}", choices.join("\n")),
        LocalAction { .. } => {
            "Continue in the local selection or consent screen. Your selected version is retained."
                .into()
        }
        Read { tool, result } => {
            format!("{tool}\n{}", serde_json::to_string_pretty(result).unwrap())
        }
        AwaitingReview { .. } => {
            "The exact operation is ready for your local review. Nothing has been committed.".into()
        }
        DraftPatch { draft, .. } => format!(
            "Draft updated; local validation and review are still required.\n{}",
            serde_json::to_string_pretty(draft).unwrap()
        ),
        Rejected { kind, message } => format!("{kind}: {message}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixture;
    fn fixture() -> (tempfile::TempDir, App) {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("provider");
        let p = Project::init(&root, "climate".into(), Some("serving".into())).unwrap();
        let req = test_fixture::table_request();
        for a in &req.assets {
            let path = p.serving_root().unwrap().join(&a.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            test_fixture::write_parquet(&path, &[1, 2]);
        }
        mesh_core::peer::publish(&p, &req).unwrap();
        let journal = OperationJournal::open(t.path().join("journal")).unwrap();
        (
            t,
            App::new(
                TuiOptions {
                    project_root: root,
                    agent_profile: None,
                    source_catalogue: None,
                },
                journal,
            ),
        )
    }
    fn settled(app: &mut App) {
        let start = Instant::now();
        while app.pending.is_some() {
            assert!(start.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(5));
            app.poll_core();
        }
    }
    fn chosen() -> ProductSelection {
        ProductSelection {
            reference: "product://climate/observations".into(),
            version: "v1".into(),
        }
    }
    #[test]
    fn local_picker_carries_exact_version_denial_and_changed_destination() {
        let (t, mut app) = fixture();
        let destination = t.path().join("copy with spaces");
        app.submit_local(
            LocalPrompt::Stage(chosen()),
            destination.to_string_lossy().into(),
        )
        .unwrap();
        settled(&mut app);
        assert!(
            matches!(&app.review,Some(Review::Stage(p)) if p.version=="v1" && p.destination==destination)
        );
        app.handle_review_key(KeyCode::Char('n'));
        assert!(!destination.exists());
        app.submit_local(
            LocalPrompt::Stage(chosen()),
            destination.to_string_lossy().into(),
        )
        .unwrap();
        settled(&mut app);
        std::fs::write(&destination, "concurrent change").unwrap();
        app.handle_review_key(KeyCode::Char('y'));
        settled(&mut app);
        assert_eq!(
            std::fs::read_to_string(destination).unwrap(),
            "concurrent change"
        );
        assert!(app.status.contains("failed_before_commit"));
    }
    #[test]
    fn inspection_denial_then_success_keeps_local_evidence_without_model() {
        let (_t, mut app) = fixture();
        let inspection = Inspection::Table {
            columns: vec!["temperature".into()],
            filter: None,
            aggregate: None,
            aggregate_column: None,
            limit: 1,
        };
        app.review = Some(Review::Scientific {
            selection: chosen(),
            inspection: inspection.clone(),
        });
        app.handle_review_key(KeyCode::Char('n'));
        assert!(app.pending.is_none());
        app.review = Some(Review::Scientific {
            selection: chosen(),
            inspection,
        });
        app.handle_review_key(KeyCode::Char('y'));
        settled(&mut app);
        assert!(app.views.catalog.text.as_ref().unwrap().contains("11"));
        assert!(
            app.views
                .catalog
                .text
                .as_ref()
                .unwrap()
                .contains("local_inspection")
        );
    }
    #[test]
    fn publication_local_assets_form_observes_columns_and_retains_on_cancel() {
        let (_t, mut app) = fixture();
        app.submit_local(
            LocalPrompt::DraftPath("table".into()),
            "datasets/observations/v1/part-000.parquet".into(),
        )
        .unwrap();
        assert!(matches!(app.review, Some(Review::DraftAssets(_))));
        app.handle_review_key(KeyCode::Char('y'));
        settled(&mut app);
        assert!(
            matches!(&app.input,InputMode::Local{prompt:LocalPrompt::DraftField{pointer,..},..} if pointer=="/product_id")
        );
        app.handle_local_input(KeyCode::Esc);
        assert!(app.draft.is_some());
        assert!(
            app.draft_observations
                .as_ref()
                .unwrap()
                .to_string()
                .contains("temperature")
        );
        let manifest =
            std::fs::read(app.options.project_root.join("serving/manifest.json")).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&manifest).unwrap()["revision"],
            1
        );
    }
}
