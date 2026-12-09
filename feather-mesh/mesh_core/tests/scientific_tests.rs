mod support;
use mesh_core::{
    peer::*,
    services::{interactive_operations::*, scientific::*},
};
use serde_json::json;
use std::{collections::BTreeMap, fs};
fn fixture() -> (tempfile::TempDir, Project, PublicationRequest) {
    let tmp = tempfile::tempdir().unwrap();
    let p = Project::init(
        tmp.path().join("provider"),
        "climate".into(),
        Some("serving".into()),
    )
    .unwrap();
    let req = support::table_request();
    for (i, a) in req.assets.iter().enumerate() {
        let path = p.serving_root().unwrap().join(&a.path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        support::write_parquet(&path, &[1 + i as i32 * 2, 2 + i as i32 * 2]);
    }
    publish(&p, &req).unwrap();
    (tmp, p, req)
}
fn selection() -> ProductSelection {
    ProductSelection {
        reference: "product://climate/observations".into(),
        version: "v1".into(),
    }
}
#[test]
fn projection_filter_count_and_aggregates_are_real_registered_reads() {
    let (_tmp, p, _) = fixture();
    let schema = inspect(&p, &selection(), &Inspection::Schema).unwrap();
    assert_eq!(schema["source"], "local_inspection");
    assert_eq!(schema["result"]["assets"][0]["row_count"], 2);
    let query = Inspection::Table {
        columns: vec!["temperature".into()],
        filter: Some(Filter {
            column: "station_id".into(),
            op: Predicate::Gt,
            value: json!(2),
        }),
        aggregate: None,
        aggregate_column: None,
        limit: 1,
    };
    let result = inspect(&p, &selection(), &query).unwrap();
    assert_eq!(result["result"]["rows"], json!([{"temperature":13}]));
    assert_eq!(result["result"]["matching_rows"], 2);
    assert_eq!(result["result"]["truncated"], true);
    for (aggregate, expected) in [
        (Aggregate::Count, 4.0),
        (Aggregate::Sum, 50.0),
        (Aggregate::Mean, 12.5),
        (Aggregate::Min, 11.0),
        (Aggregate::Max, 14.0),
    ] {
        let query = Inspection::Table {
            columns: vec![],
            filter: None,
            aggregate: Some(aggregate),
            aggregate_column: Some("temperature".into()),
            limit: 10,
        };
        assert_eq!(
            inspect(&p, &selection(), &query).unwrap()["result"]["value"].as_f64(),
            Some(expected)
        );
    }
    let extra = p.serving_root().unwrap().join("unregistered.parquet");
    support::write_parquet(&extra, &[999]);
    let query = Inspection::Table {
        columns: vec![],
        filter: None,
        aggregate: Some(Aggregate::Count),
        aggregate_column: None,
        limit: 1,
    };
    assert_eq!(
        inspect(&p, &selection(), &query).unwrap()["result"]["value"],
        4
    );
}
#[test]
fn bounded_reads_reject_unknown_fields_bad_bounds_removed_peers_and_withdrawal() {
    let (tmp, p, _) = fixture();
    let bad = Inspection::Table {
        columns: vec!["fabricated".into()],
        filter: None,
        aggregate: None,
        aggregate_column: None,
        limit: 1,
    };
    assert!(inspect(&p, &selection(), &bad).is_err());
    let client = Project::init(tmp.path().join("client"), "client".into(), None).unwrap();
    support::configure_client(&client, &p.serving_root().unwrap());
    let client = Project::open(client.root()).unwrap();
    assert!(inspect(&client, &selection(), &Inspection::Schema).is_ok());
    fs::remove_file(client.root().join("peers/nearby-climate")).unwrap();
    assert!(inspect(&client, &selection(), &Inspection::Schema).is_err());
    withdraw(&p, "observations", "v1", "corrected").unwrap();
    assert!(inspect(&p, &selection(), &Inspection::Schema).is_err());
}
#[test]
fn oversized_queries_do_not_return_misleading_partial_counts() {
    let (_tmp, p, mut req) = fixture();
    support::write_parquet(
        &p.serving_root().unwrap().join(&req.assets[0].path),
        &(0..10001).collect::<Vec<_>>(),
    );
    req.version = "v3".into();
    publish(&p, &req).unwrap();
    let mut chosen = selection();
    chosen.version = "v3".into();
    let query = Inspection::Table {
        columns: vec![],
        filter: None,
        aggregate: Some(Aggregate::Count),
        aggregate_column: None,
        limit: 1,
    };
    assert!(
        inspect(&p, &chosen, &query)
            .unwrap_err()
            .to_string()
            .contains("10000")
    );
}
#[test]
fn raster_window_has_known_pixels_and_band_window_limits() {
    let (_tmp, p, mut req) = fixture();
    let path = p.serving_root().unwrap().join("grid.tif");
    support::write_geotiff(&path);
    req.product_id = "raster".into();
    req.data_kind = DataKind::Raster;
    req.data_format = DataFormat::Geotiff;
    req.table = None;
    req.assets = vec![DeclaredAsset {
        id: "grid".into(),
        path: "grid.tif".into(),
        role: "data".into(),
        media_type: "image/tiff".into(),
        digest_opt_out: false,
        raster: None,
    }];
    req.raster = Some(RasterPublication {
        datetime: Some("2026-01-01T00:00:00Z".into()),
        start_datetime: None,
        end_datetime: None,
        bbox: [-76., 44., -75., 45.],
        semantics: BTreeMap::from([("units".into(), "mm/day".into())]),
    });
    publish(&p, &req).unwrap();
    let s = ProductSelection {
        reference: "product://climate/raster".into(),
        version: "v1".into(),
    };
    let query = Inspection::Raster {
        asset: "grid".into(),
        band: 1,
        x: 0,
        y: 1,
        width: 2,
        height: 1,
    };
    assert_eq!(
        inspect(&p, &s, &query).unwrap()["result"]["pixels"],
        json!([[9, 10]])
    );
    for (band, x, w) in [(0, 0, 1), (2, 0, 1), (1, 2, 1), (1, 0, 4097)] {
        assert!(
            inspect(
                &p,
                &s,
                &Inspection::Raster {
                    asset: "grid".into(),
                    band,
                    x,
                    y: 0,
                    width: w,
                    height: 1
                }
            )
            .is_err()
        );
    }
    let example = example(&p, &s).unwrap();
    assert_eq!(example["status"], "generated_not_executed");
    assert!(
        example["code"]
            .as_str()
            .unwrap()
            .contains("Window(0, 0, 2, 2)")
    );
}
#[test]
fn producer_observations_precede_validation_and_update_diff_binds_review() {
    let (_tmp, p, mut req) = fixture();
    let mut draft = serde_json::to_value(&req).unwrap();
    draft["description"] = json!("");
    let observations = inspect_draft_assets(&p, &draft).unwrap();
    assert!(
        observations["missing_fields"]
            .as_array()
            .unwrap()
            .contains(&json!("description"))
    );
    assert_eq!(observations["assets"][0]["result"]["row_count"], 2);
    req.version = "v2".into();
    req.description = "Updated description".into();
    req.table
        .as_mut()
        .unwrap()
        .column_units
        .insert("temperature".into(), "kelvin".into());
    let prepared = prepare_publication_against(p.root(), req.clone(), Some(&selection())).unwrap();
    assert_eq!(
        prepared.comparison.as_ref().unwrap()["changes"]["description"]["after"],
        "Updated description"
    );
    assert_eq!(
        execute_publication(&prepared).state,
        OperationState::Committed
    );
    let mut second = selection();
    second.version = "v2".into();
    let comparison = compare(&p, &[selection(), second]).unwrap();
    assert!(comparison["mismatches"].to_string().contains("units"));
    assert_eq!(comparison["products"][0]["source"], "manifest");
    assert_eq!(
        execute_publication(&prepared).state,
        OperationState::FailedBeforeCommit
    );
    assert_eq!(
        reconcile(&RecoveryIdentity::from(&prepared)).unwrap(),
        OperationState::Committed
    );
}

#[test]
fn scientific_search_identifies_which_declared_fields_matched() {
    let (_t, p, _) = fixture();
    let page = mesh_core::services::catalog_service::query_catalog(
        &p,
        mesh_core::services::catalog_service::CatalogQuery {
            text: Some("celsius".into()),
            limit: 10,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].match_basis, vec!["table"]);
    assert!(page.coverage.iter().all(|c| c.available));
}
