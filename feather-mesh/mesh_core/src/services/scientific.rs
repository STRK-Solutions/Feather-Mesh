//! Bounded scientific reads. Only registered, freshly resolved inventory is read.
//! Results carry their source; declarations never become observations by copying them.
use super::peer_access::{self as peer, PeerError, PeerResult, Project, ResolvedProduct};
use parquet::{
    file::{reader::FileReader, serialized_reader::SerializedFileReader},
    record::Field,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs::File, io::BufReader};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ROWS: usize = 10_000;
fn invalid(message: impl Into<String>) -> PeerError {
    PeerError::Validation {
        field: "inspection".into(),
        message: message.into(),
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProductSelection {
    pub reference: String,
    pub version: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    pub column: String,
    pub op: Predicate,
    pub value: Value,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Predicate {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aggregate {
    Count,
    Sum,
    Mean,
    Min,
    Max,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum Inspection {
    Schema,
    Table {
        columns: Vec<String>,
        #[serde(default)]
        filter: Option<Filter>,
        #[serde(default)]
        aggregate: Option<Aggregate>,
        #[serde(default)]
        aggregate_column: Option<String>,
        limit: usize,
    },
    Raster {
        asset: String,
        band: u16,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
}

pub fn inspect(
    project: &Project,
    selection: &ProductSelection,
    request: &Inspection,
) -> PeerResult<Value> {
    let resolved = peer::resolve(
        project,
        &selection.reference,
        &selection.version,
        None,
        false,
    )?;
    let before = resolved
        .assets
        .iter()
        .map(|a| super::interactive_operations::path_state(&a.project_access_path))
        .collect::<PeerResult<Vec<_>>>()?;
    let result = match request {
        Inspection::Schema => observe_schema(&resolved)?,
        Inspection::Table {
            columns,
            filter,
            aggregate,
            aggregate_column,
            limit,
        } => table(
            &resolved,
            columns,
            filter.as_ref(),
            aggregate.as_ref(),
            aggregate_column.as_deref(),
            *limit,
        )?,
        Inspection::Raster {
            asset,
            band,
            x,
            y,
            width,
            height,
        } => raster(&resolved, asset, *band, [*x, *y, *width, *height])?,
    };
    // Recheck visibility/revision after the read. Do not return a result from a changed route.
    let current = peer::resolve(
        project,
        &selection.reference,
        &selection.version,
        None,
        false,
    )?;
    let after = current
        .assets
        .iter()
        .map(|a| super::interactive_operations::path_state(&a.project_access_path))
        .collect::<PeerResult<Vec<_>>>()?;
    if before != after
        || serde_json::to_value(&current.assets)? != serde_json::to_value(&resolved.assets)?
        || current.manifest_revision != resolved.manifest_revision
    {
        return Err(PeerError::Conflict(
            "inventory changed during inspection".into(),
        ));
    }
    Ok(
        json!({"reference":selection.reference,"version":selection.version,"manifest_revision":resolved.manifest_revision,"source":"local_inspection","observed_at":chrono::Utc::now().to_rfc3339(),"integrity_verified":false,"result":result}),
    )
}
fn reader(path: &std::path::Path) -> PeerResult<SerializedFileReader<File>> {
    let file = File::open(path)?;
    if file.metadata()?.len() > MAX_BYTES {
        return Err(invalid(
            "asset exceeds the 64 MiB local inspection bound; use the generated SDK example",
        ));
    }
    SerializedFileReader::new(file).map_err(|e| PeerError::Parquet(e.to_string()))
}
fn decoder(path: &std::path::Path) -> PeerResult<tiff::decoder::Decoder<BufReader<File>>> {
    let mut limits = tiff::decoder::Limits::default();
    limits.decoding_buffer_size = 8 * 1024 * 1024;
    limits.intermediate_buffer_size = 8 * 1024 * 1024;
    tiff::decoder::Decoder::new(BufReader::new(File::open(path)?))
        .map(|d| d.with_limits(limits))
        .map_err(|e| PeerError::GeoTiff(e.to_string()))
}
pub fn observe_schema(product: &ResolvedProduct) -> PeerResult<Value> {
    let mut facts = Vec::new();
    if product.assets.len() > 100 {
        return Err(invalid("at most 100 assets per inspection"));
    }
    for asset in &product.assets {
        let fact = match product.data_kind {
            peer::DataKind::Table => {
                let r = reader(&asset.project_access_path)?;
                let m = r.metadata().file_metadata();
                json!({"asset":asset.id,"columns":m.schema().get_fields().iter().map(|f| json!({"name":f.name(),"physical_type":format!("{f:?}")})).collect::<Vec<_>>(),"row_count":m.num_rows()})
            }
            peer::DataKind::Raster => {
                let mut d = decoder(&asset.project_access_path)?;
                let (w, h) = d
                    .dimensions()
                    .map_err(|e| PeerError::GeoTiff(e.to_string()))?;
                let keys = d.get_tag_u16_vec(tiff::tags::Tag::GeoKeyDirectoryTag).ok();
                let crs = keys
                    .as_ref()
                    .and_then(|k| peer::epsg_from_geo_keys(k))
                    .map(|epsg| format!("EPSG:{epsg}"));
                let scale = d.get_tag_f64_vec(tiff::tags::Tag::ModelPixelScaleTag).ok();
                let tie = d.get_tag_f64_vec(tiff::tags::Tag::ModelTiepointTag).ok();
                let matrix = d
                    .get_tag_f64_vec(tiff::tags::Tag::ModelTransformationTag)
                    .ok();
                let affine = if let Some(m) = matrix.as_ref().filter(|m| m.len() == 16) {
                    Some([m[0], m[1], m[3], m[4], m[5], m[7]])
                } else {
                    scale
                        .as_ref()
                        .filter(|v| v.len() >= 2)
                        .zip(tie.as_ref().filter(|v| v.len() >= 6))
                        .map(|(s, t)| [s[0], 0., t[3] - t[0] * s[0], 0., -s[1], t[4] + t[1] * s[1]])
                };
                let corners = affine.map(|a| {
                    [
                        [0., 0.],
                        [w as f64, 0.],
                        [w as f64, h as f64],
                        [0., h as f64],
                    ]
                    .map(|[x, y]| [a[0] * x + a[1] * y + a[2], a[3] * x + a[4] * y + a[5]])
                });
                let resolution = affine.map(|a| [a[0].hypot(a[3]), a[1].hypot(a[4])]);
                json!({"asset":asset.id,"width":w,"height":h,"bands":d.get_tag_u32(tiff::tags::Tag::SamplesPerPixel).unwrap_or(1),"crs":crs,"geo_keys":keys,"pixel_scale":scale,"tiepoints":tie,"transform":affine,"extent_corners":corners,"resolution":resolution,"nodata":d.get_tag_ascii_string(tiff::tags::Tag::GdalNodata).ok()})
            }
        };
        facts.push(fact);
    }
    Ok(
        json!({"assets":facts,"scope":"physical metadata read locally; scientific meanings and units remain producer declarations"}),
    )
}
fn scalar(field: &Field) -> PeerResult<Value> {
    Ok(match field {
        Field::Null => Value::Null,
        Field::Bool(v) => json!(v),
        Field::Byte(v) => json!(v),
        Field::Short(v) => json!(v),
        Field::Int(v) => json!(v),
        Field::Long(v) => json!(v),
        Field::UByte(v) => json!(v),
        Field::UShort(v) => json!(v),
        Field::UInt(v) => json!(v),
        Field::ULong(v) => json!(v),
        Field::Float(v) => json!(v),
        Field::Double(v) => json!(v),
        Field::Str(v) if v.len() <= 1024 => json!(v),
        Field::Date(v) => json!(
            chrono::NaiveDate::from_ymd_opt(1970, 1, 1)
                .unwrap()
                .checked_add_signed(chrono::Duration::days(i64::from(*v)))
                .ok_or_else(|| invalid("date outside supported range"))?
                .to_string()
        ),
        Field::TimestampMillis(v) => json!(
            chrono::DateTime::from_timestamp_millis(*v)
                .ok_or_else(|| invalid("timestamp outside supported range"))?
                .to_rfc3339()
        ),
        Field::TimestampMicros(v) => json!(
            chrono::DateTime::from_timestamp_micros(*v)
                .ok_or_else(|| invalid("timestamp outside supported range"))?
                .to_rfc3339()
        ),
        _ => {
            return Err(invalid(
                "query supports bounded primitive numeric, boolean and UTF-8 columns",
            ));
        }
    })
}
fn predicate(v: &Value, f: &Filter) -> bool {
    if v.is_null() {
        return false;
    }
    // Preserve all 64 integer bits before considering floating-point comparison.
    let integer = |value: &Value| {
        value
            .as_i64()
            .map(i128::from)
            .or_else(|| value.as_u64().map(i128::from))
    };
    let order = integer(v)
        .zip(integer(&f.value))
        .map(|(a, b)| a.cmp(&b))
        .or_else(|| {
            v.as_f64()
                .zip(f.value.as_f64())
                .and_then(|(a, b)| a.partial_cmp(&b))
        })
        .or_else(|| v.as_str().zip(f.value.as_str()).map(|(a, b)| a.cmp(b)));
    match f.op {
        Predicate::Eq => v == &f.value || order == Some(std::cmp::Ordering::Equal),
        Predicate::Ne => v != &f.value && order != Some(std::cmp::Ordering::Equal),
        Predicate::Lt => order.is_some_and(|o| o.is_lt()),
        Predicate::Le => order.is_some_and(|o| o.is_le()),
        Predicate::Gt => order.is_some_and(|o| o.is_gt()),
        Predicate::Ge => order.is_some_and(|o| o.is_ge()),
    }
}
fn table(
    p: &ResolvedProduct,
    columns: &[String],
    filter: Option<&Filter>,
    aggregate: Option<&Aggregate>,
    aggregate_column: Option<&str>,
    limit: usize,
) -> PeerResult<Value> {
    let descriptor = p
        .table
        .as_ref()
        .ok_or_else(|| invalid("selected product is not a table"))?;
    if limit == 0
        || limit > 100
        || columns.len() > 32
        || (columns.is_empty() && descriptor.columns.len() > 32)
    {
        return Err(invalid(
            "limit must be 1..100 and projection at most 32 columns",
        ));
    }
    if aggregate.is_some_and(|a| !matches!(a, Aggregate::Count)) && aggregate_column.is_none() {
        return Err(invalid("aggregate_column is required"));
    }
    for c in columns
        .iter()
        .map(String::as_str)
        .chain(filter.map(|f| f.column.as_str()))
        .chain(aggregate_column)
    {
        if !descriptor.columns.contains_key(c) {
            return Err(invalid(format!("unknown column {c}")));
        }
    }
    if p.assets.iter().map(|a| a.size).sum::<u64>() > MAX_BYTES {
        return Err(invalid("inventory exceeds 64 MiB inspection bound"));
    }
    let mut scanned = 0;
    let mut matched = 0;
    let mut rows = Vec::new();
    let mut output_bytes = 0;
    let mut values = Vec::new();
    let mut decoded_bytes = 0_i64;
    for asset in &p.assets {
        let r = reader(&asset.project_access_path)?;
        for group in r.metadata().row_groups() {
            let size = group.total_byte_size();
            if size < 0 {
                return Err(invalid("negative decoded row group size"));
            }
            decoded_bytes = decoded_bytes
                .checked_add(size)
                .ok_or_else(|| invalid("decoded row group size overflow"))?;
        }
        if decoded_bytes < 0 || decoded_bytes > MAX_BYTES as i64 {
            return Err(invalid("decoded Parquet data exceeds 64 MiB bound"));
        }
        for row in r
            .get_row_iter(None)
            .map_err(|e| PeerError::Parquet(e.to_string()))?
        {
            if scanned == MAX_ROWS {
                return Err(invalid(
                    "query exceeds 10000 rows; no partial count or aggregate returned",
                ));
            }
            scanned += 1;
            let row = row.map_err(|e| PeerError::Parquet(e.to_string()))?;
            let fields: BTreeMap<_, _> = row.get_column_iter().collect();
            if let Some(f) = filter {
                let v = fields
                    .get(&f.column)
                    .ok_or_else(|| invalid("physical schema changed"))?;
                if !predicate(&scalar(v)?, f) {
                    continue;
                }
            }
            matched += 1;
            if let Some(c) = aggregate_column {
                let v = scalar(
                    fields
                        .get(&c.to_string())
                        .ok_or_else(|| invalid("physical schema changed"))?,
                )?;
                if !v.is_null() {
                    values.push(
                        v.as_f64()
                            .filter(|v| v.is_finite())
                            .ok_or_else(|| invalid("aggregate requires finite numeric values"))?,
                    );
                }
            }
            if rows.len() < limit && aggregate.is_none() {
                let names: Vec<_> = if columns.is_empty() {
                    descriptor.columns.keys().collect()
                } else {
                    columns.iter().collect()
                };
                let mut result = serde_json::Map::new();
                for c in names {
                    result.insert(
                        c.clone(),
                        scalar(
                            fields
                                .get(c)
                                .ok_or_else(|| invalid("physical schema changed"))?,
                        )?,
                    );
                }
                let row = Value::Object(result);
                let bytes = row.to_string().len();
                if output_bytes + bytes <= 48 * 1024 {
                    output_bytes += bytes;
                    rows.push(row);
                }
            }
        }
    }
    let calculation = aggregate.map(|a| match a {
        Aggregate::Count => json!(matched),
        Aggregate::Sum => json!(values.iter().sum::<f64>()),
        Aggregate::Mean => {
            if values.is_empty() {
                Value::Null
            } else {
                json!(values.iter().sum::<f64>() / values.len() as f64)
            }
        }
        Aggregate::Min => values
            .iter()
            .copied()
            .reduce(f64::min)
            .map_or(Value::Null, |v| json!(v)),
        Aggregate::Max => values
            .iter()
            .copied()
            .reduce(f64::max)
            .map_or(Value::Null, |v| json!(v)),
    });
    Ok(
        json!({"rows":rows,"scanned_rows":scanned,"matching_rows":matched,"truncated":aggregate.is_none() && matched>rows.len(),"aggregate":aggregate,"value":calculation,"source":"calculation","scope":"all registered rows within explicit bounds; nulls excluded from numeric aggregates"}),
    )
}
fn raster(p: &ResolvedProduct, id: &str, band: u16, window: [u32; 4]) -> PeerResult<Value> {
    if p.data_kind != peer::DataKind::Raster {
        return Err(invalid("selected product is not a raster"));
    }
    let a = p
        .assets
        .iter()
        .find(|a| a.id == id)
        .ok_or_else(|| invalid("unknown registered asset"))?;
    let mut d = decoder(&a.project_access_path)?;
    let err = |e: tiff::TiffError| PeerError::GeoTiff(e.to_string());
    let (iw, ih) = d.dimensions().map_err(err)?;
    let samples = d.get_tag_u32(tiff::tags::Tag::SamplesPerPixel).unwrap_or(1);
    let [x, y, w, h] = window;
    if w == 0
        || h == 0
        || u64::from(w) * u64::from(h) > 4096
        || x.checked_add(w).is_none_or(|v| v > iw)
        || y.checked_add(h).is_none_or(|v| v > ih)
        || band == 0
        || u32::from(band) > samples
    {
        return Err(invalid(
            "window outside raster, invalid band, or more than 4096 pixels",
        ));
    }
    if d.get_tag_u32(tiff::tags::Tag::PlanarConfiguration)
        .unwrap_or(1)
        != 1
    {
        return Err(invalid(
            "planar raster requires the generated Rasterio example",
        ));
    }
    let (cw, ch) = d.chunk_dimensions();
    let across = iw.div_ceil(cw);
    let mut chunks = BTreeMap::new();
    let mut pixels = Vec::new();
    for py in y..y + h {
        let mut row = Vec::new();
        for px in x..x + w {
            let index = (py / ch) * across + px / cw;
            if !chunks.contains_key(&index) {
                if chunks.len() >= 16 {
                    return Err(invalid("window exceeds 16 decoded chunks"));
                }
                let (dw, dh) = d.chunk_data_dimensions(index);
                if u64::from(dw) * u64::from(dh) * u64::from(samples) * 8 > 8 * 1024 * 1024 {
                    return Err(invalid("raster chunk exceeds 8 MiB bound"));
                }
                chunks.insert(index, (dw, d.read_chunk(index).map_err(err)?));
            }
            let (dw, data) = &chunks[&index];
            let offset = (((py % ch) * dw + px % cw) * samples + u32::from(band) - 1) as usize;
            macro_rules! pixel {
                ($v:expr) => {
                    $v.get(offset).map(|v| json!(v))
                };
            }
            use tiff::decoder::DecodingResult::*;
            let value = match data {
                U8(v) => pixel!(v),
                U16(v) => pixel!(v),
                U32(v) => pixel!(v),
                U64(v) => pixel!(v),
                I8(v) => pixel!(v),
                I16(v) => pixel!(v),
                I32(v) => pixel!(v),
                I64(v) => pixel!(v),
                F32(v) => pixel!(v),
                F64(v) => pixel!(v),
                _ => None,
            }
            .ok_or_else(|| invalid("unsupported sample type or layout"))?;
            row.push(value);
        }
        pixels.push(row);
    }
    Ok(
        json!({"asset":id,"band":band,"window":window,"pixels":pixels,"decoded_chunks":chunks.len(),"nodata":d.get_tag_ascii_string(tiff::tags::Tag::GdalNodata).ok(),"scope":"raw stored pixels; nodata is not masked"}),
    )
}

/// Complete manifest evidence for comparisons; no paths or contact information.
pub fn evidence(p: &ResolvedProduct) -> Value {
    json!({"reference":peer::reference(&p.namespace,&p.product_id),"version":p.version,"manifest_revision":p.manifest_revision,"source":"manifest","provenance":{"scientific_meanings_units_time_policy_lineage_limitations":"producer_declaration","physical_schema_grid_dimensions":"publication_inspection_recorded_in_manifest","current_bytes":"not_checked"},"data_kind":p.data_kind,"data_format":p.data_format,"description":p.description,"intended_use":p.intended_use,"limitations":p.limitations,"usage_policy":p.usage_policy,"quality":p.quality,"classification":p.classification,"lineage":p.lineage,"table":p.table,"raster":p.raster,"assets":p.assets.iter().map(|a|json!({"id":a.id,"size":a.size,"role":a.role,"raster":a.raster})).collect::<Vec<_>>(),"local_inspection":{"availability":"not_checked"}})
}
pub fn compare(project: &Project, selections: &[ProductSelection]) -> PeerResult<Value> {
    if !(2..=4).contains(&selections.len()) {
        return Err(invalid("compare two to four exact versions"));
    }
    let products = selections
        .iter()
        .map(|s| peer::resolve(project, &s.reference, &s.version, None, false))
        .collect::<PeerResult<Vec<_>>>()?;
    let mut mismatches = Vec::new();
    for p in &products[1..] {
        if p.data_kind != products[0].data_kind {
            mismatches.push("different data kinds");
        }
        if p.table.as_ref().map(|t| &t.column_units)
            != products[0].table.as_ref().map(|t| &t.column_units)
        {
            mismatches.push("different declared units or variables; conversion is not established");
        }
        if p.raster
            .as_ref()
            .map(|r| (&r.crs, r.width, r.height, r.bbox))
            != products[0]
                .raster
                .as_ref()
                .map(|r| (&r.crs, r.width, r.height, r.bbox))
        {
            mismatches.push("different raster grids or coverage; alignment is not established");
        }
        if p.table.as_ref().map(|t| &t.columns) != products[0].table.as_ref().map(|t| &t.columns) {
            mismatches.push("different physical schemas");
        }
        if p.raster
            .as_ref()
            .map(|r| (&r.datetime, &r.start_datetime, &r.end_datetime))
            != products[0]
                .raster
                .as_ref()
                .map(|r| (&r.datetime, &r.start_datetime, &r.end_datetime))
        {
            mismatches.push("different declared observation times or intervals");
        }
        if p.raster.as_ref().map(|r| r.transform)
            != products[0].raster.as_ref().map(|r| r.transform)
        {
            mismatches.push("different native transforms or resolution");
        }
        if p.quality != products[0].quality {
            mismatches.push("different declared quality tiers");
        }
        if p.usage_policy != products[0].usage_policy {
            mismatches.push("different usage policies");
        }
    }
    mismatches.sort();
    mismatches.dedup();
    Ok(
        json!({"products":products.iter().map(evidence).collect::<Vec<_>>(),"mismatches":mismatches,"source":"manifest_comparison","scope":"differences are not a scientific fitness verdict; unknown units, time, resolution or semantics require producer clarification"}),
    )
}

/// Deterministic code generation, never execution. Names come from registered descriptors.
pub fn example(project: &Project, selection: &ProductSelection) -> PeerResult<Value> {
    let p = peer::resolve(
        project,
        &selection.reference,
        &selection.version,
        None,
        false,
    )?;
    let quote = |s: &str| serde_json::to_string(s).unwrap();
    let mut code = format!(
        "from feam import Project\nproject = Project.open({})\n",
        quote(&project.root().to_string_lossy())
    );
    let reference = quote(&selection.reference);
    let version = quote(&selection.version);
    if let Some(table) = &p.table {
        let columns = table.columns.keys().take(8).cloned().collect::<Vec<_>>();
        code.push_str(&format!("import polars as pl\nquery = project.scan_table({reference}, version={version})\nresult = query.select({}).head(100).collect()\nprint(result)\n",serde_json::to_string(&columns)?));
    } else {
        let a = p
            .assets
            .first()
            .ok_or_else(|| invalid("empty registered inventory"))?;
        let raster = a
            .raster
            .as_ref()
            .or(p.raster.as_ref())
            .ok_or_else(|| invalid("missing raster descriptor"))?;
        code.push_str(&format!("import rasterio\nfrom rasterio.windows import Window\nproduct = project.resolve({reference}, version={version})\nasset = next(a for a in product.assets if a.id == {})\nwith rasterio.open(asset.path) as raster:\n    result = raster.read(1, window=Window(0, 0, {}, {}))\n    print(result)\n",quote(&a.id),raster.width.min(2),raster.height.min(2)));
    }
    Ok(
        json!({"reference":selection.reference,"version":selection.version,"manifest_revision":p.manifest_revision,"status":"generated_not_executed","source":"manifest","code":code,"scope":"names and band bounds from registered inspection descriptors; run locally with the installed FEAM SDK and Polars or Rasterio"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integer_filters_preserve_values_above_float_precision() {
        let filter = Filter {
            column: "id".into(),
            op: Predicate::Eq,
            value: json!(9007199254740992_u64),
        };
        assert!(!predicate(&json!(9007199254740993_u64), &filter));
        assert!(predicate(&json!(9007199254740992_u64), &filter));
        let filter = Filter {
            column: "id".into(),
            op: Predicate::Gt,
            value: json!(i64::MAX),
        };
        assert!(predicate(&json!(u64::MAX), &filter));
        let filter = Filter {
            column: "id".into(),
            op: Predicate::Lt,
            value: json!(u64::MAX),
        };
        assert!(predicate(&json!(-1), &filter));
    }
}
