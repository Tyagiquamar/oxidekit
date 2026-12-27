pub mod error;
pub mod fuzzy;
pub mod jobs;
pub mod limits;
pub mod pipeline;
pub mod registry;

pub use error::{OxideError, Result};
pub use fuzzy::{FuzzyMatch, fuzzy_match, rank_items};
pub use jobs::{CancellationToken, JobCoordinator, JobHandle, ProgressUpdate};
pub use limits::SecurityLimits;
pub use pipeline::{
    DataKind, PipelineExecution, PipelineSpec, PipelineStepSpec, StepKind, StepOutput, StepTrace,
    validate_pipeline,
};
pub use registry::{ToolCategory, ToolId, ToolMeta, all_tools, find_tool};

/// Formats a byte count using binary IEC units (B, KiB, MiB, GiB, TiB).
pub fn format_bytes_iec(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut idx = 0;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    format!("{value:.2} {}", UNITS[idx])
}

/// Formats a duration in microseconds concisely for UI status bars.
pub fn format_duration_us(us: u128) -> String {
    if us < 1_000 {
        format!("{us} µs")
    } else if us < 1_000_000 {
        format!("{:.2} ms", us as f64 / 1_000.0)
    } else {
        format!("{:.2} s", us as f64 / 1_000_000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_and_durations() {
        assert_eq!(format_bytes_iec(0), "0 B");
        assert_eq!(format_bytes_iec(512), "512 B");
        assert_eq!(format_bytes_iec(1536), "1.50 KiB");
        assert_eq!(format_bytes_iec(1024 * 1024 * 5), "5.00 MiB");
        assert_eq!(format_duration_us(42), "42 µs");
        assert_eq!(format_duration_us(2_500), "2.50 ms");
        assert_eq!(format_duration_us(1_500_000), "1.50 s");
    }
}
