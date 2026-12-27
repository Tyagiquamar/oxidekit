use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use oxidekit_core::{CancellationToken, PipelineSpec, SecurityLimits};
use oxidekit_crypto::{HashAlgorithm, hash_bytes, hash_file_streaming, jwt};
use oxidekit_data::{DataFormat, IndexedDataFile, pipeline_exec::execute_pipeline};
use oxidekit_encoding::{
    Base64Variant, base64_decode, base64_encode, url_decode, url_encode_component,
};
use oxidekit_generators::{UuidOptions, UuidVersion, convert_timestamp, generate_uuids};
use oxidekit_regex::{RegexFlags, search_file_mmap};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "oxidekit",
    version,
    about = "Offline-first developer toolbox and large structured data explorer"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Format, minify, validate, query, or diff JSON
    Json {
        #[command(subcommand)]
        action: JsonCmd,
    },
    /// Convert between JSON, YAML, TOML, XML, and CSV
    Convert {
        /// Input file path (omit or '-' for stdin)
        input: Option<PathBuf>,
        #[arg(long, value_enum)]
        from: Option<FormatArg>,
        #[arg(long, value_enum)]
        to: FormatArg,
    },
    /// Base64 encode or decode
    Base64 {
        #[command(subcommand)]
        action: Base64Cmd,
    },
    /// URL percent-encode or decode
    Url {
        #[command(subcommand)]
        action: UrlCmd,
    },
    /// Inspect or verify JWT locally (never transmits tokens)
    Jwt {
        #[command(subcommand)]
        action: JwtCmd,
    },
    /// Compute file or stdin checksums
    Hash {
        #[arg(long, default_value = "blake3")]
        algorithm: String,
        /// Optional input file (reads stdin when omitted)
        file: Option<PathBuf>,
    },
    /// Regex search over files using mmap
    Regex {
        #[command(subcommand)]
        action: RegexCmd,
    },
    /// Compare two text or JSON files
    Diff {
        before: PathBuf,
        after: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Generate UUID v4 or v7
    Uuid {
        #[arg(long, default_value = "4")]
        version: u8,
        #[arg(long, default_value_t = 1)]
        count: usize,
        #[arg(long)]
        uppercase: bool,
    },
    /// Convert Unix timestamps or ISO 8601 strings
    Timestamp {
        #[arg(default_value = "now")]
        value: String,
        #[arg(long, default_value = "UTC")]
        tz: String,
    },
    /// Inspect large structured data files (JSONL, CSV, TSV, logs, Parquet)
    Data {
        #[command(subcommand)]
        action: DataCmd,
    },
    /// Execute saved transformation pipelines defined in TOML
    Pipeline {
        #[command(subcommand)]
        action: PipelineCmd,
    },
}

#[derive(Subcommand)]
enum JsonCmd {
    Format {
        file: Option<PathBuf>,
        #[arg(long, default_value_t = 2)]
        indent: usize,
    },
    Minify {
        file: Option<PathBuf>,
    },
    Validate {
        file: Option<PathBuf>,
    },
    Query {
        expression: String,
        file: Option<PathBuf>,
    },
    Diff {
        before: PathBuf,
        after: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum FormatArg {
    Json,
    Yaml,
    Toml,
    Xml,
    Csv,
}

#[derive(Subcommand)]
enum Base64Cmd {
    Encode {
        file: Option<PathBuf>,
        #[arg(long)]
        url_safe: bool,
    },
    Decode {
        file: Option<PathBuf>,
        #[arg(long)]
        url_safe: bool,
    },
}

#[derive(Subcommand)]
enum UrlCmd {
    Encode { value: Option<String> },
    Decode { value: Option<String> },
}

#[derive(Subcommand)]
enum JwtCmd {
    Decode {
        token: String,
    },
    Verify {
        token: String,
        secret_or_pem_file: String,
    },
}

#[derive(Subcommand)]
enum RegexCmd {
    Search {
        pattern: String,
        file: PathBuf,
        #[arg(short = 'i', long)]
        ignore_case: bool,
        #[arg(long, default_value_t = 500)]
        max_matches: usize,
    },
}

#[derive(Subcommand)]
enum DataCmd {
    Inspect {
        file: PathBuf,
        #[arg(long, default_value_t = 10)]
        rows: usize,
    },
}

#[derive(Subcommand)]
enum PipelineCmd {
    Run {
        workflow: PathBuf,
        #[arg(long)]
        input: Option<PathBuf>,
    },
}

fn read_input_text(path: Option<&Path>) -> Result<String> {
    match path {
        Some(p) if p != Path::new("-") => {
            std::fs::read_to_string(p).with_context(|| format!("failed reading {}", p.display()))
        }
        _ => {
            let mut s = String::new();
            io::stdin().read_to_string(&mut s)?;
            Ok(s)
        }
    }
}

fn read_input_bytes(path: Option<&Path>) -> Result<Vec<u8>> {
    match path {
        Some(p) if p != Path::new("-") => {
            std::fs::read(p).with_context(|| format!("failed reading {}", p.display()))
        }
        _ => {
            let mut buf = Vec::new();
            io::stdin().read_to_end(&mut buf)?;
            Ok(buf)
        }
    }
}

fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let limits = SecurityLimits::default();
    let cancel = CancellationToken::new();

    match cli.command {
        Commands::Json { action } => match action {
            JsonCmd::Format { file, indent } => {
                let text = read_input_text(file.as_deref())?;
                let res = oxidekit_json::format_json(&text, indent, &limits)?;
                let mut stdout = io::BufWriter::new(io::stdout().lock());
                stdout.write_all(res.output.as_bytes())?;
                stdout.write_all(b"\n")?;
                stdout.flush()?;
                if !res.large_integers.is_empty() {
                    eprintln!(
                        "note: preserved {} integer(s) exceeding 2^53",
                        res.large_integers.len()
                    );
                }
            }
            JsonCmd::Minify { file } => {
                let text = read_input_text(file.as_deref())?;
                let res = oxidekit_json::minify_json(&text, &limits)?;
                let mut stdout = io::BufWriter::new(io::stdout().lock());
                stdout.write_all(res.output.as_bytes())?;
                stdout.write_all(b"\n")?;
                stdout.flush()?;
            }
            JsonCmd::Validate { file } => {
                let text = read_input_text(file.as_deref())?;
                let report = oxidekit_json::validate_json(&text, &limits);
                if report.valid {
                    println!(
                        "valid ({}, {} nodes, depth {})",
                        report.root_type, report.node_count, report.max_depth
                    );
                } else {
                    eprintln!(
                        "invalid: {}",
                        report.error.unwrap_or_else(|| "unknown error".into())
                    );
                    return Ok(ExitCode::from(2));
                }
            }
            JsonCmd::Query { expression, file } => {
                let text = read_input_text(file.as_deref())?;
                println!(
                    "{}",
                    oxidekit_json::query_jsonpath(&text, &expression, &limits)?
                );
            }
            JsonCmd::Diff { before, after } => {
                let a = std::fs::read_to_string(&before)?;
                let b = std::fs::read_to_string(&after)?;
                let diff = oxidekit_diff::diff_json_structural(&a, &b, &limits)?;
                print!("{}", oxidekit_diff::format_structural_report(&diff));
                if !diff.is_empty() {
                    return Ok(ExitCode::from(1));
                }
            }
        },
        Commands::Convert { input, from, to } => {
            let text = read_input_text(input.as_deref())?;
            let detected = from.unwrap_or_else(|| {
                match input
                    .as_deref()
                    .and_then(|p| p.extension())
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("yaml" | "yml") => FormatArg::Yaml,
                    Some("toml") => FormatArg::Toml,
                    Some("xml") => FormatArg::Xml,
                    Some("csv") => FormatArg::Csv,
                    _ => FormatArg::Json,
                }
            });
            let json_mid = match detected {
                FormatArg::Json => oxidekit_json::convert::ConversionResult {
                    output: text,
                    warnings: Vec::new(),
                },
                FormatArg::Yaml => oxidekit_json::convert::yaml_to_json(&text, &limits)?,
                FormatArg::Toml => oxidekit_json::convert::toml_to_json(&text, &limits)?,
                FormatArg::Xml => oxidekit_json::convert::xml_to_json(&text, &limits)?,
                FormatArg::Csv => oxidekit_json::convert::csv_to_json(&text, &limits)?,
            };
            let mid_warnings = json_mid.warnings;
            let out = match to {
                FormatArg::Json if !matches!(detected, FormatArg::Json) => {
                    oxidekit_json::convert::ConversionResult {
                        output: json_mid.output,
                        warnings: Vec::new(),
                    }
                }
                FormatArg::Json => oxidekit_json::convert::ConversionResult {
                    output: oxidekit_json::format_json(&json_mid.output, 2, &limits)?.output,
                    warnings: Vec::new(),
                },
                FormatArg::Yaml => oxidekit_json::convert::json_to_yaml(&json_mid.output, &limits)?,
                FormatArg::Toml => oxidekit_json::convert::json_to_toml(&json_mid.output, &limits)?,
                FormatArg::Xml => oxidekit_json::convert::json_to_xml(&json_mid.output, &limits)?,
                FormatArg::Csv => oxidekit_json::convert::json_to_csv(&json_mid.output, &limits)?,
            };
            for w in mid_warnings.iter().chain(out.warnings.iter()) {
                eprintln!("warning: {w}");
            }
            let mut stdout = io::BufWriter::new(io::stdout().lock());
            stdout.write_all(out.output.as_bytes())?;
            if !out.output.ends_with('\n') {
                stdout.write_all(b"\n")?;
            }
            stdout.flush()?;
        }
        Commands::Base64 { action } => match action {
            Base64Cmd::Encode { file, url_safe } => {
                let bytes = read_input_bytes(file.as_deref())?;
                let variant = if url_safe {
                    Base64Variant::UrlSafeNoPad
                } else {
                    Base64Variant::Standard
                };
                let mut stdout = io::BufWriter::new(io::stdout().lock());
                stdout.write_all(base64_encode(&bytes, variant).as_bytes())?;
                stdout.write_all(b"\n")?;
                stdout.flush()?;
            }
            Base64Cmd::Decode { file, url_safe } => {
                let text = read_input_text(file.as_deref())?;
                let variant = if url_safe {
                    Base64Variant::UrlSafeNoPad
                } else {
                    Base64Variant::Standard
                };
                let decoded = base64_decode(&text, variant)?;
                let mut stdout = io::BufWriter::new(io::stdout().lock());
                stdout.write_all(&decoded)?;
                stdout.flush()?;
            }
        },
        Commands::Url { action } => match action {
            UrlCmd::Encode { value } => {
                let text = match value {
                    Some(v) => v,
                    None => read_input_text(None)?,
                };
                println!(
                    "{}",
                    url_encode_component(text.trim_end_matches(['\r', '\n']))
                );
            }
            UrlCmd::Decode { value } => {
                let text = match value {
                    Some(v) => v,
                    None => read_input_text(None)?,
                };
                println!("{}", url_decode(text.trim_end_matches(['\r', '\n']), true)?);
            }
        },
        Commands::Jwt { action } => match action {
            JwtCmd::Decode { token } => {
                let info = jwt::inspect_jwt(&token)?;
                println!(
                    "Header:\n{}\n\nPayload:\n{}",
                    info.header_json, info.payload_json
                );
                eprintln!("status: NOT VERIFIED (decoded locally only)");
            }
            JwtCmd::Verify {
                token,
                secret_or_pem_file,
            } => {
                let material = if Path::new(&secret_or_pem_file).is_file() {
                    std::fs::read_to_string(&secret_or_pem_file)?
                } else {
                    secret_or_pem_file
                };
                let info = jwt::verify_jwt_signature(&token, &material, true)?;
                match info.verification {
                    jwt::VerificationStatus::Verified { algorithm } => {
                        println!("VERIFIED ({algorithm})");
                    }
                    jwt::VerificationStatus::Failed { reason } => {
                        eprintln!("VERIFICATION FAILED: {reason}");
                        return Ok(ExitCode::from(2));
                    }
                    jwt::VerificationStatus::NotVerified => {
                        return Ok(ExitCode::from(2));
                    }
                }
            }
        },
        Commands::Hash { algorithm, file } => {
            let algo = HashAlgorithm::parse(&algorithm)?;
            if algo.is_legacy() {
                eprintln!("warning: {}", oxidekit_crypto::LEGACY_HASH_WARNING);
            }
            let digest = match file {
                Some(ref path) => hash_file_streaming(path, algo, &cancel)?,
                None => hash_bytes(&read_input_bytes(None)?, algo),
            };
            println!("{digest}");
        }
        Commands::Regex { action } => match action {
            RegexCmd::Search {
                pattern,
                file,
                ignore_case,
                max_matches,
            } => {
                let mut flags = RegexFlags::default_interactive();
                flags.case_insensitive = ignore_case;
                let res = search_file_mmap(&file, &pattern, &flags, max_matches, &limits, &cancel)?;
                for hit in res.matches {
                    println!("{}:{}", hit.line_number, hit.line_preview);
                }
                eprintln!(
                    "scanned {} lines in {}",
                    res.lines_scanned,
                    oxidekit_core::format_duration_us(res.elapsed_us)
                );
            }
        },
        Commands::Diff {
            before,
            after,
            json,
        } => {
            let a = std::fs::read_to_string(&before)?;
            let b = std::fs::read_to_string(&after)?;
            if json {
                let diff = oxidekit_diff::diff_json_structural(&a, &b, &limits)?;
                print!("{}", oxidekit_diff::format_structural_report(&diff));
                if !diff.is_empty() {
                    return Ok(ExitCode::from(1));
                }
            } else {
                let diff = oxidekit_diff::diff_text(&a, &b, 3);
                print!("{}", diff.unified_patch);
                if diff.added > 0 || diff.removed > 0 {
                    return Ok(ExitCode::from(1));
                }
            }
        }
        Commands::Uuid {
            version,
            count,
            uppercase,
        } => {
            let ver = if version == 7 {
                UuidVersion::V7
            } else {
                UuidVersion::V4
            };
            for id in generate_uuids(UuidOptions {
                version: ver,
                count,
                uppercase,
                hyphens: true,
                urn: false,
            }) {
                println!("{id}");
            }
        }
        Commands::Timestamp { value, tz } => {
            let ts = convert_timestamp(&value, &tz)?;
            println!("UTC:      {}", ts.iso_utc);
            println!("Local:    {} ({})", ts.target_tz_formatted, ts.target_tz);
            println!("Seconds:  {}", ts.unix_seconds);
            println!("Millis:   {}", ts.unix_millis);
            println!("Nanos:    {}", ts.unix_nanos);
        }
        Commands::Data { action } => match action {
            DataCmd::Inspect { file, rows } => {
                let fmt = DataFormat::detect(&file);
                if fmt == DataFormat::Parquet {
                    let preview = oxidekit_data::parquet_reader::read_parquet_page(&file, 0, rows)?;
                    println!(
                        "Format: {} | Rows: {} | Row groups: {} | Version: {}",
                        fmt.label(),
                        preview.metadata.num_rows,
                        preview.metadata.num_row_groups,
                        preview.metadata.version
                    );
                    println!("Columns: {}", preview.headers.join(", "));
                    for row in preview.rows {
                        println!("{}", row.join(" | "));
                    }
                    return Ok(ExitCode::SUCCESS);
                }
                let mut indexed = IndexedDataFile::open_and_index(&file, &limits, &cancel, |_| {})?;
                println!(
                    "Format: {} | Size: {} | Lines: {}",
                    indexed.format().label(),
                    oxidekit_core::format_bytes_iec(indexed.file_size_bytes()),
                    indexed.total_lines()
                );
                if !indexed.columns().is_empty() {
                    println!("Columns: {}", indexed.columns().join(", "));
                }
                for (i, line) in indexed.read_lines(0, rows).into_iter().enumerate() {
                    println!("{:>4}: {line}", i + 1);
                }
            }
        },
        Commands::Pipeline { action } => match action {
            PipelineCmd::Run { workflow, input } => {
                let toml_text = std::fs::read_to_string(&workflow)
                    .with_context(|| format!("failed reading {}", workflow.display()))?;
                let spec = PipelineSpec::from_toml(&toml_text)?;
                let data = read_input_text(input.as_deref())?;
                let exec = execute_pipeline(&spec, &data, &limits, &cancel)?;
                print!("{}", exec.final_output);
                if !exec.final_output.ends_with('\n') {
                    println!();
                }
                for trace in &exec.traces {
                    eprintln!(
                        "step {}: {} ({}, {} -> {} bytes)",
                        trace.index + 1,
                        trace.kind.label(),
                        oxidekit_core::format_duration_us(trace.elapsed_us),
                        trace.input_bytes,
                        trace.output_bytes
                    );
                }
            }
        },
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(1)
        }
    }
}
