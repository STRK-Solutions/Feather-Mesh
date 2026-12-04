//! Derived STAC 1.1.0 projection for registered raster versions.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{Map, Value, json};

use crate::peer::{
    DataKind, Lifecycle, PeerError, PeerResult, Project, ResolvedProduct, list_registered,
    raster_time_bounds, reference, resolve,
};

pub const STAC_VERSION: &str = "1.1.0";
pub const STAC_API_VERSION: &str = "1.0.0";
pub const CONFORMANCE_CLASSES: &[&str] = &[
    "https://api.stacspec.org/v1.0.0/core",
    "https://api.stacspec.org/v1.0.0/collections",
    "https://api.stacspec.org/v1.0.0/ogcapi-features",
    "https://api.stacspec.org/v1.0.0/item-search",
    "http://www.opengis.net/spec/ogcapi-features-1/1.0/conf/core",
    "http://www.opengis.net/spec/ogcapi-features-1/1.0/conf/geojson",
];

#[derive(Debug, Clone)]
pub struct StacItem {
    pub id: String,
    pub collection_id: String,
    pub namespace: String,
    pub product_id: String,
    pub version: String,
    pub manifest_revision: u64,
    pub bbox: [f64; 4],
    footprint: Vec<[f64; 2]>,
    pub start_datetime: DateTime<Utc>,
    pub end_datetime: DateTime<Utc>,
    pub value: Value,
}

pub fn collection_id(namespace: &str, product_id: &str) -> String {
    format!("{namespace}--{product_id}")
}

pub fn item_id(namespace: &str, product_id: &str, version: &str) -> String {
    format!("{namespace}--{product_id}--{version}")
}

pub fn collections(project: &Project) -> PeerResult<Vec<Value>> {
    let mut values: BTreeMap<String, Value> = BTreeMap::new();
    for item in items(project)? {
        let start = item
            .start_datetime
            .to_rfc3339_opts(SecondsFormat::AutoSi, true);
        let end = item
            .end_datetime
            .to_rfc3339_opts(SecondsFormat::AutoSi, true);
        if let Some(existing) = values.get_mut(&item.collection_id) {
            let interval = &mut existing["extent"]["temporal"]["interval"][0];
            let previous_start = DateTime::parse_from_rfc3339(
                interval[0].as_str().expect("generated temporal extent"),
            )
            .expect("validated time");
            let previous_end = DateTime::parse_from_rfc3339(
                interval[1].as_str().expect("generated temporal extent"),
            )
            .expect("validated time");
            if item.start_datetime < previous_start {
                interval[0] = json!(start);
            }
            if item.end_datetime > previous_end {
                interval[1] = json!(end);
            }
            let bbox = &mut existing["extent"]["spatial"]["bbox"][0];
            for (index, coordinate) in item.bbox.iter().enumerate() {
                let previous = bbox[index].as_f64().expect("generated bbox");
                bbox[index] = json!(if index < 2 {
                    previous.min(*coordinate)
                } else {
                    previous.max(*coordinate)
                });
            }
        }
        values.entry(item.collection_id.clone()).or_insert_with(|| {
            json!({
                "stac_version": STAC_VERSION,
                "type": "Collection",
                "id": item.collection_id,
                "title": format!("{} raster product", item.product_id),
                "description": format!("Registered raster product product://{}/{}", item.namespace, item.product_id),
                "license": "proprietary",
                "extent": {"spatial": {"bbox": [item.bbox]}, "temporal": {"interval": [[start, end]]}},
                "links": [],
                "summaries": {"feam:namespace": [item.namespace], "feam:product_id": [item.product_id]}
            })
        });
    }
    Ok(values.into_values().collect())
}

pub fn items(project: &Project) -> PeerResult<Vec<StacItem>> {
    let mut result = Vec::new();
    for (namespace, product, revision) in list_registered(project)? {
        for version in product.versions {
            if version.lifecycle != Lifecycle::Active || version.data_kind != DataKind::Raster {
                continue;
            }
            let mut resolved = match resolve(
                project,
                &reference(&namespace, &product.id),
                &version.version,
                None,
                false,
            ) {
                Ok(resolved) => resolved,
                // A removed/broken route is not discoverable through this projection.
                Err(PeerError::PeerUnavailable(_)) | Err(PeerError::Withdrawn(_)) => continue,
                Err(err) => return Err(err),
            };
            if resolved.assets.len() > 1 && resolved.assets.iter().all(|a| a.raster.is_some()) {
                for asset in std::mem::take(&mut resolved.assets) {
                    let mut one = resolved.clone();
                    one.raster = asset.raster.clone();
                    one.assets = vec![asset.clone()];
                    let mut item = item_from_resolved(one, revision)?;
                    // A suffix outside the version token alphabet keeps the single-asset IDs stable.
                    let suffix = asset
                        .id
                        .as_bytes()
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>();
                    item.id = format!("{}~{}", item.id, suffix);
                    item.value["id"] = json!(item.id);
                    result.push(item);
                }
            } else {
                result.push(item_from_resolved(resolved, revision)?);
            }
        }
    }
    result.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(result)
}

pub fn item_from_resolved(
    resolved: ResolvedProduct,
    manifest_revision: u64,
) -> PeerResult<StacItem> {
    let descriptor = resolved
        .raster
        .as_ref()
        .ok_or_else(|| PeerError::Validation {
            field: "data_kind".into(),
            message: "STAC projection requires a raster descriptor".into(),
        })?;
    let id = item_id(&resolved.namespace, &resolved.product_id, &resolved.version);
    let collection = collection_id(&resolved.namespace, &resolved.product_id);
    let mut assets = Map::new();
    for asset in &resolved.assets {
        assets.insert(
            asset.id.clone(),
            json!({
                "href": file_uri(&asset.project_access_path),
                "type": asset.media_type,
                "roles": [asset.role],
                "title": asset.id,
                "feam:asset_id": asset.id,
                "feam:product": reference(&resolved.namespace, &resolved.product_id),
                "feam:version": resolved.version,
            }),
        );
    }
    let [west, south, east, north] = descriptor.bbox;
    let geometry = json!({
        "type": "Polygon",
        "coordinates": [[[west, south], [east, south], [east, north], [west, north], [west, south]]]
    });
    let (start_datetime, end_datetime) = raster_time_bounds(
        descriptor.datetime.as_deref(),
        descriptor.start_datetime.as_deref(),
        descriptor.end_datetime.as_deref(),
    )?;
    let mut value = json!({
        "stac_version": STAC_VERSION,
        "type": "Feature",
        "id": id,
        "collection": collection,
        "bbox": descriptor.bbox,
        "geometry": geometry,
        "properties": {
            "datetime": descriptor.datetime,
            "proj:shape": [descriptor.height, descriptor.width],
            "proj:epsg": descriptor.crs.as_deref().and_then(|crs| crs.strip_prefix("EPSG:")).and_then(|code| code.parse::<u16>().ok()),
            "feam:native_crs": descriptor.crs,
            "raster:bands": [{"data_type": descriptor.color_type, "nodata": descriptor.nodata}],
            "feam:namespace": resolved.namespace,
            "feam:product_id": resolved.product_id,
            "feam:version": resolved.version,
            "feam:manifest_revision": manifest_revision,
            "feam:owner_team": resolved.owner_team,
            "feam:producer": resolved.producer,
            "feam:usage_policy": resolved.usage_policy,
            "feam:semantics": descriptor.semantics,
            "feam:lineage": resolved.lineage,
        },
        "assets": assets,
        "links": []
    });
    if let Some(t) = descriptor.transform {
        // The STAC projection extension uses row-major affine order.
        value["properties"]["proj:transform"] =
            json!([t[1], t[2], t[0], t[4], t[5], t[3], 0, 0, 1]);
        value["properties"]["feam:native_resolution"] = json!([t[1].hypot(t[4]), t[2].hypot(t[5])]);
        value["geometry"]["coordinates"] = json!([descriptor.footprint]);
        let bands: Vec<_> = descriptor
            .band_types
            .iter()
            .enumerate()
            .map(|(index, ty)| {
                let mut band = json!({"data_type":ty});
                if let Some(description) = descriptor.semantics.get(&format!("band_{}", index + 1))
                {
                    band["description"] = json!(description);
                }
                if let Some(raw) = &descriptor.nodata {
                    let raw = raw.trim_end_matches('\0');
                    band["nodata"] = match raw.parse::<f64>() {
                        Ok(v) if v.is_finite() => json!(v),
                        _ => json!(raw.to_lowercase()),
                    };
                }
                band
            })
            .collect();
        value["properties"]["raster:bands"] = json!(bands);
        for asset in value["assets"]
            .as_object_mut()
            .expect("asset map")
            .values_mut()
        {
            asset["bands"] = json!(bands);
        }
    }
    if descriptor.datetime.is_none() {
        value["properties"]["start_datetime"] = json!(descriptor.start_datetime);
        value["properties"]["end_datetime"] = json!(descriptor.end_datetime);
    }
    validate_item(&value)?;
    Ok(StacItem {
        id,
        collection_id: collection,
        namespace: resolved.namespace,
        product_id: resolved.product_id,
        version: resolved.version,
        manifest_revision,
        bbox: descriptor.bbox,
        footprint: descriptor.footprint.clone(),
        start_datetime,
        end_datetime,
        value,
    })
}

/// Local, pinned profile validation. It verifies the fields that the supported
/// STAC 1.1.0 profile emits before a schema validator/client is involved.
pub fn validate_item(item: &Value) -> PeerResult<()> {
    let object = item
        .as_object()
        .ok_or_else(|| invalid("item", "must be an object"))?;
    required_string(object, "stac_version")?;
    if object.get("stac_version").and_then(Value::as_str) != Some(STAC_VERSION) {
        return Err(invalid("stac_version", "must be 1.1.0"));
    }
    if object.get("type").and_then(Value::as_str) != Some("Feature") {
        return Err(invalid("type", "must be Feature"));
    }
    required_string(object, "id")?;
    required_string(object, "collection")?;
    if object
        .get("bbox")
        .and_then(Value::as_array)
        .is_none_or(|bbox| bbox.len() != 4)
    {
        return Err(invalid("bbox", "must contain four coordinates"));
    }
    let properties = object
        .get("properties")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("properties", "must be an object"))?;
    if !properties.contains_key("datetime") {
        return Err(invalid(
            "datetime",
            "is required, including null for intervals",
        ));
    }
    for field in ["datetime", "start_datetime", "end_datetime"] {
        if properties
            .get(field)
            .is_some_and(|value| !value.is_null() && !value.is_string())
        {
            return Err(invalid(field, "must be an RFC 3339 string"));
        }
    }
    raster_time_bounds(
        properties.get("datetime").and_then(Value::as_str),
        properties.get("start_datetime").and_then(Value::as_str),
        properties.get("end_datetime").and_then(Value::as_str),
    )?;
    if object
        .get("geometry")
        .and_then(Value::as_object)
        .and_then(|geometry| geometry.get("type"))
        .and_then(Value::as_str)
        != Some("Polygon")
    {
        return Err(invalid("geometry", "must be a polygon"));
    }
    if object
        .get("assets")
        .and_then(Value::as_object)
        .is_none_or(Map::is_empty)
    {
        return Err(invalid("assets", "must contain a registered asset"));
    }
    Ok(())
}

pub fn file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut encoded = String::new();
    for byte in raw.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            encoded.push(*byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    format!("file://{encoded}")
}

pub fn path_from_file_uri(value: &str) -> PeerResult<PathBuf> {
    let encoded = value
        .strip_prefix("file://")
        .ok_or_else(|| invalid("asset.href", "must be a file URI"))?;
    let mut bytes = Vec::with_capacity(encoded.len());
    let source = encoded.as_bytes();
    let mut index = 0;
    while index < source.len() {
        if source[index] == b'%' {
            if index + 2 >= source.len() {
                return Err(invalid(
                    "asset.href",
                    "contains an incomplete percent escape",
                ));
            }
            let high = hex(source[index + 1])
                .ok_or_else(|| invalid("asset.href", "contains an invalid percent escape"))?;
            let low = hex(source[index + 2])
                .ok_or_else(|| invalid("asset.href", "contains an invalid percent escape"))?;
            bytes.push(high * 16 + low);
            index += 3;
        } else {
            bytes.push(source[index]);
            index += 1;
        }
    }
    let decoded = String::from_utf8(bytes).map_err(|_| invalid("asset.href", "is not UTF-8"))?;
    let path = PathBuf::from(decoded);
    if !path.is_absolute() {
        return Err(invalid("asset.href", "must contain an absolute local path"));
    }
    Ok(path)
}

pub fn search(
    items: &[StacItem],
    collection: Option<&str>,
    bbox: Option<[f64; 4]>,
    datetime: Option<&str>,
) -> Vec<StacItem> {
    items
        .iter()
        .filter(|item| {
            collection.is_none_or(|collection| item.collection_id == collection)
                && bbox.is_none_or(|query| {
                    intersects(item.bbox, query) && footprint_intersects(&item.footprint, query)
                })
                && datetime.is_none_or(|query| {
                    matches_datetime(item.start_datetime, item.end_datetime, query)
                })
        })
        .cloned()
        .collect()
}

fn intersects(
    [left, bottom, right, top]: [f64; 4],
    [q_left, q_bottom, q_right, q_top]: [f64; 4],
) -> bool {
    left <= q_right && right >= q_left && bottom <= q_top && top >= q_bottom
}

fn footprint_intersects(ring: &[[f64; 2]], [west, south, east, north]: [f64; 4]) -> bool {
    // The earlier extent check covers the rectangle's two separating axes.
    // Each edge of the counterclockwise convex granule supplies another.
    let corners = [[west, south], [east, south], [east, north], [west, north]];
    ring.windows(2).all(|edge| {
        let [x, y] = edge[0];
        let dx = edge[1][0] - x;
        let dy = edge[1][1] - y;
        corners
            .iter()
            .any(|[qx, qy]| dx * (qy - y) >= dy * (qx - x))
    })
}

fn matches_datetime(start: DateTime<Utc>, end: DateTime<Utc>, query: &str) -> bool {
    if let Some((query_start, query_end)) = query.split_once('/') {
        let lower = if query_start == ".." {
            None
        } else {
            DateTime::parse_from_rfc3339(query_start).ok()
        };
        let upper = if query_end == ".." {
            None
        } else {
            DateTime::parse_from_rfc3339(query_end).ok()
        };
        if (query_start != ".." && lower.is_none())
            || (query_end != ".." && upper.is_none())
            || lower.zip(upper).is_some_and(|(lower, upper)| lower > upper)
        {
            return false;
        }
        // A query matches when its closed interval overlaps the item's interval.
        lower.is_none_or(|lower| end >= lower) && upper.is_none_or(|upper| start <= upper)
    } else {
        DateTime::parse_from_rfc3339(query).is_ok_and(|instant| start <= instant && end >= instant)
    }
}

fn required_string(object: &Map<String, Value>, key: &str) -> PeerResult<()> {
    if object
        .get(key)
        .and_then(Value::as_str)
        .is_some_and(|value| !value.is_empty())
    {
        Ok(())
    } else {
        Err(invalid(key, "is required"))
    }
}
fn invalid(field: &str, message: &str) -> PeerError {
    PeerError::Validation {
        field: field.into(),
        message: message.into(),
    }
}
fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotated_grid_excludes_points_only_in_its_bounding_box() {
        let diamond = [[0., 1.], [1., 0.], [2., 1.], [1., 2.], [0., 1.]];
        assert!(footprint_intersects(&diamond, [1., 1., 1., 1.]));
        assert!(!footprint_intersects(&diamond, [0., 0., 0.1, 0.1]));
        assert!(footprint_intersects(&diamond, [0., 1., 0., 1.]));
        assert!(footprint_intersects(&[], [0., 0., 0.1, 0.1]));
    }
    #[test]
    fn local_file_uris_round_trip_spaces_unicode_and_reserved_characters() {
        let path = Path::new("/tmp/with spaces/é#?.tiff");
        let uri = file_uri(path);
        assert_eq!(uri, "file:///tmp/with%20spaces/%C3%A9%23%3F.tiff");
        assert_eq!(path_from_file_uri(&uri).unwrap(), path);
    }
}
