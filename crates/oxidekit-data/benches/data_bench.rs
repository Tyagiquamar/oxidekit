use criterion::{Criterion, criterion_group, criterion_main};
use oxidekit_core::{CancellationToken, SecurityLimits};
use oxidekit_data::IndexedDataFile;
use std::hint::black_box;
use std::io::{BufWriter, Write};

fn create_jsonl_fixture(lines: usize) -> tempfile::NamedTempFile {
    let tmp = tempfile::Builder::new()
        .suffix(".jsonl")
        .tempfile()
        .unwrap();
    {
        let mut w = BufWriter::new(tmp.as_file());
        for i in 0..lines {
            let level = if i % 50 == 0 {
                "error"
            } else if i % 10 == 0 {
                "warn"
            } else {
                "info"
            };
            writeln!(
                w,
                r#"{{"id":{i},"ts":"2026-12-27T00:00:00Z","level":"{level}","service":"svc-{}","latency_ms":{}}}"#,
                i % 8,
                (i * 17) % 500
            )
            .unwrap();
        }
        w.flush().unwrap();
    }
    tmp
}

fn bench_data_explorer(c: &mut Criterion) {
    let fixture = create_jsonl_fixture(50_000);
    let limits = SecurityLimits::default();
    let cancel = CancellationToken::new();

    c.bench_function("jsonl_index_50k_lines", |b| {
        b.iter(|| {
            IndexedDataFile::open_and_index(
                black_box(fixture.path()),
                black_box(&limits),
                black_box(&cancel),
                |_| {},
            )
            .unwrap()
        })
    });

    let mut indexed =
        IndexedDataFile::open_and_index(fixture.path(), &limits, &cancel, |_| {}).unwrap();

    c.bench_function("jsonl_random_read_60_lines_at_40k", |b| {
        b.iter(|| black_box(indexed.read_lines(40_000, 60)))
    });

    c.bench_function("jsonl_search_substring_50k_lines", |b| {
        b.iter(|| {
            indexed
                .search_substring(black_box("error"), 500, black_box(&cancel))
                .unwrap()
        })
    });
}

criterion_group!(benches, bench_data_explorer);
criterion_main!(benches);
