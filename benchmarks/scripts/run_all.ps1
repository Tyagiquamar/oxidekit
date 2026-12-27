param(
    [int]$LifecycleIters = 30,
    [int]$WorkloadIters = 30,
    [int]$WarmupIters = 3
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$env:OXIDE_LIFECYCLE_ITERS = "$LifecycleIters"
$env:OXIDE_WORKLOAD_ITERS = "$WorkloadIters"
$env:OXIDE_WARMUP_ITERS = "$WarmupIters"

Write-Host "1/4 Generating deterministic datasets (seed=20261227)..."
python "$PSScriptRoot\generate_datasets.py"

Write-Host "2/4 Running desktop lifecycle & process-tree memory benchmarks..."
python "$PSScriptRoot\bench_app_lifecycle.py"

Write-Host "3/4 Running CLI workload equivalence & performance benchmarks..."
python "$PSScriptRoot\bench_workloads.py"

Write-Host "4/4 Generating CSV, JSON, Markdown, SVG charts, and HTML report..."
python "$PSScriptRoot\generate_report.py"

Write-Host "Benchmark suite complete: $Root\benchmarks\reports\index.html"
