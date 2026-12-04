use super::*;

/// Return the native GDAL affine coefficients after checking the advertised
/// WGS84 extent against the four outer corners of a pixel-is-area grid.
pub(super) fn grid(
    reader: &mut Decoder<BufReader<File>>,
    width: u32,
    height: u32,
    crs: Option<&str>,
    profile: &RasterPublication,
) -> PeerResult<([f64; 6], Vec<[f64; 2]>)> {
    raster_time_bounds(
        profile.datetime.as_deref(),
        profile.start_datetime.as_deref(),
        profile.end_datetime.as_deref(),
    )?;
    let invalid = || {
        validation(
            "raster.transform",
            "a finite 2D pixel-is-area affine transform is required",
        )
    };
    let keys = reader
        .get_tag_u16_vec(Tag::GeoKeyDirectoryTag)
        .map_err(|_| invalid())?;
    let (entries, _) = keys.get(4..).ok_or_else(invalid)?.as_chunks::<4>();
    if entries
        .iter()
        .any(|entry| entry[0] == 1025 && entry[3] != 1)
    {
        return Err(invalid());
    }
    let transform = if let Ok(m) = reader.get_tag_f64_vec(Tag::ModelTransformationTag) {
        if m.len() != 16 || m[12..] != [0., 0., 0., 1.] {
            return Err(invalid());
        }
        [m[3], m[0], m[1], m[7], m[4], m[5]]
    } else {
        let scale = reader
            .get_tag_f64_vec(Tag::ModelPixelScaleTag)
            .map_err(|_| invalid())?;
        let tie = reader
            .get_tag_f64_vec(Tag::ModelTiepointTag)
            .map_err(|_| invalid())?;
        if scale.len() != 3 || tie.len() != 6 || scale[0] <= 0. || scale[1] <= 0. {
            return Err(invalid());
        }
        [
            tie[3] - tie[0] * scale[0],
            scale[0],
            0.,
            tie[4] + tie[1] * scale[1],
            0.,
            -scale[1],
        ]
    };
    if !transform.iter().all(|v| v.is_finite())
        || transform[1] * transform[5] == transform[2] * transform[4]
    {
        return Err(invalid());
    }
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    let mut ring = Vec::with_capacity(5);
    for (i, j) in [
        (0., 0.),
        (width as f64, 0.),
        (width as f64, height as f64),
        (0., height as f64),
    ] {
        let x = transform[0] + transform[1] * i + transform[2] * j;
        let y = transform[3] + transform[4] * i + transform[5] * j;
        let (lon, lat) = match crs {
            Some("EPSG:4326") => (x, y),
            Some("EPSG:3857") => (
                (x / 6378137.).to_degrees(),
                (y / 6378137.).sinh().atan().to_degrees(),
            ),
            _ => {
                return Err(validation(
                    "raster.crs",
                    "validated WGS84 footprints support EPSG:4326 and EPSG:3857",
                ));
            }
        };
        if !(-180.0..=180.0).contains(&lon) || !(-90.0..=90.0).contains(&lat) {
            return Err(invalid());
        }
        ring.push([lon, lat]);
        bounds = [
            bounds[0].min(lon),
            bounds[1].min(lat),
            bounds[2].max(lon),
            bounds[3].max(lat),
        ];
    }
    if bounds
        .iter()
        .zip(profile.bbox)
        .any(|(a, b)| !b.is_finite() || (a - b).abs() > 0.000001)
    {
        return Err(validation(
            "raster.bbox",
            "declared WGS84 extent differs from the inspected pixel grid",
        ));
    }
    // GeoJSON exterior rings are counterclockwise. Raster rows usually run southward.
    if transform[1] * transform[5] - transform[2] * transform[4] < 0. {
        ring.reverse();
    }
    ring.push(ring[0]);
    Ok((transform, ring))
}

pub(super) fn band_types(reader: &mut Decoder<BufReader<File>>) -> PeerResult<Vec<String>> {
    let invalid = || {
        validation(
            "raster.bands",
            "unsupported TIFF sample format or bit depth",
        )
    };
    let samples = reader
        .find_tag_unsigned::<usize>(Tag::SamplesPerPixel)
        .map_err(|_| invalid())?
        .unwrap_or(1);
    let bits = reader
        .find_tag_unsigned_vec::<u16>(Tag::BitsPerSample)
        .map_err(|_| invalid())?
        .unwrap_or_else(|| vec![1; samples]);
    let formats = reader
        .find_tag_unsigned_vec::<u16>(Tag::SampleFormat)
        .map_err(|_| invalid())?
        .unwrap_or_else(|| vec![1; samples]);
    if samples == 0 || bits.len() != samples || formats.len() != samples {
        return Err(invalid());
    }
    bits.into_iter()
        .zip(formats)
        .map(|(depth, format)| {
            let prefix = match (format, depth) {
                (1, 1 | 2 | 4) => return Ok("uint8".into()),
                (1, 8 | 16 | 32 | 64) => "uint",
                (2, 8 | 16 | 32 | 64) => "int",
                (3, 16 | 32 | 64) => "float",
                _ => return Err(invalid()),
            };
            Ok(format!("{prefix}{depth}"))
        })
        .collect()
}

pub(super) fn aggregate_rasters(
    records: Vec<RasterDescriptor>,
    schema: u32,
) -> PeerResult<Option<RasterDescriptor>> {
    let mut records = records.into_iter();
    let mut first = records
        .next()
        .ok_or_else(|| validation("assets", "empty raster inventory"))?;
    for other in records {
        if serde_json::to_value(&other)? != serde_json::to_value(&first)? {
            if schema == 1 {
                return Err(validation(
                    "raster",
                    "mixed raster descriptors require schema 2 and per-asset profiles",
                ));
            }
            return Ok(None);
        }
    }
    if schema == 1 {
        first.transform = None;
        first.footprint.clear();
        first.band_types.clear();
    }
    Ok(Some(first))
}
