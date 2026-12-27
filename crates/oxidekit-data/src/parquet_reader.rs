use arrow_cast::display::{ArrayFormatter, FormatOptions};
use oxidekit_core::{OxideError, Result};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::file::reader::{FileReader, SerializedFileReader};
use std::fs::File;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ParquetColumnMeta {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
}

#[derive(Debug, Clone)]
pub struct ParquetMetadataReport {
    pub num_rows: i64,
    pub num_row_groups: usize,
    pub version: i32,
    pub created_by: Option<String>,
    pub columns: Vec<ParquetColumnMeta>,
}

#[derive(Debug, Clone)]
pub struct ParquetPreview {
    pub metadata: ParquetMetadataReport,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

pub fn inspect_parquet_metadata(path: &Path) -> Result<ParquetMetadataReport> {
    let file = File::open(path)?;
    let reader = SerializedFileReader::new(file)
        .map_err(|e| OxideError::Parse(format!("Parquet metadata error: {e}")))?;
    let meta = reader.metadata();
    let fm = meta.file_metadata();
    let schema_descr = fm.schema_descr();
    let columns = (0..schema_descr.num_columns())
        .map(|i| {
            let col = schema_descr.column(i);
            ParquetColumnMeta {
                name: col.path().string(),
                data_type: format!("{:?}", col.physical_type()),
                nullable: col.max_def_level() > 0,
            }
        })
        .collect();

    Ok(ParquetMetadataReport {
        num_rows: fm.num_rows(),
        num_row_groups: meta.num_row_groups(),
        version: fm.version(),
        created_by: fm.created_by().map(str::to_string),
        columns,
    })
}

/// Reads a bounded page of Parquet rows via Arrow batches without loading the whole file.
pub fn read_parquet_page(path: &Path, offset: usize, limit: usize) -> Result<ParquetPreview> {
    let metadata = inspect_parquet_metadata(path)?;
    let file = File::open(path)?;
    let builder = ParquetRecordBatchReaderBuilder::try_new(file)
        .map_err(|e| OxideError::Parse(format!("Parquet reader error: {e}")))?;
    let schema = builder.schema().clone();
    let headers: Vec<String> = schema.fields().iter().map(|f| f.name().clone()).collect();
    let mut reader = builder
        .with_offset(offset)
        .with_limit(limit.max(1))
        .with_batch_size(limit.clamp(1, 1024))
        .build()
        .map_err(|e| OxideError::Parse(format!("Parquet batch build error: {e}")))?;

    let mut rows = Vec::new();
    let fmt_opts = FormatOptions::default();
    for batch_res in &mut reader {
        let batch =
            batch_res.map_err(|e| OxideError::Parse(format!("Parquet batch error: {e}")))?;
        let formatters: Vec<_> = batch
            .columns()
            .iter()
            .map(|c| ArrayFormatter::try_new(c.as_ref(), &fmt_opts))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| OxideError::Conversion(format!("Arrow format error: {e}")))?;
        for r in 0..batch.num_rows() {
            let row: Vec<String> = formatters.iter().map(|f| f.value(r).to_string()).collect();
            rows.push(row);
        }
    }

    Ok(ParquetPreview {
        metadata,
        headers,
        rows,
    })
}
