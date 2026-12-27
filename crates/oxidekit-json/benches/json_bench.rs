use criterion::{Criterion, criterion_group, criterion_main};
use oxidekit_core::SecurityLimits;
use oxidekit_json::{format_json, minify_json, query_jsonpath, validate_json};
use std::hint::black_box;

fn sample_payload() -> String {
    let items: Vec<String> = (0..500)
        .map(|i| {
            format!(
                r#"{{"id":{i},"big_id":9007199254740993{i:04},"service":"svc-{}","ok":{},"latency_ms":{:.2}}}"#,
                i % 12,
                i % 5 != 0,
                (i as f64) * 0.37
            )
        })
        .collect();
    format!(r#"{{"items":[{}]}}"#, items.join(","))
}

fn bench_json_ops(c: &mut Criterion) {
    let payload = sample_payload();
    let limits = SecurityLimits::default();

    c.bench_function("json_validate_500_items", |b| {
        b.iter(|| validate_json(black_box(&payload), black_box(&limits)))
    });
    c.bench_function("json_format_2sp_500_items", |b| {
        b.iter(|| format_json(black_box(&payload), 2, black_box(&limits)).unwrap())
    });
    c.bench_function("json_minify_500_items", |b| {
        b.iter(|| minify_json(black_box(&payload), black_box(&limits)).unwrap())
    });
    c.bench_function("jsonpath_query_500_items", |b| {
        b.iter(|| {
            query_jsonpath(
                black_box(&payload),
                "$.items[*].service",
                black_box(&limits),
            )
            .unwrap()
        })
    });
}

criterion_group!(benches, bench_json_ops);
criterion_main!(benches);
