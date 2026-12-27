use oxidekit_core::{
    CancellationToken, OxideError, PipelineExecution, PipelineSpec, PipelineStepSpec, Result,
    SecurityLimits, StepKind, StepOutput, StepTrace, validate_pipeline,
};
use oxidekit_crypto::{HashAlgorithm, hash_bytes};
use oxidekit_encoding::{
    Base64Variant, base64_decode, base64_encode, hex_decode, hex_encode,
    text::{CaseStyle, convert_case, deduplicate_lines, normalize_whitespace, sort_lines},
    url_decode, url_encode_component,
};
use oxidekit_json::{
    convert::{
        csv_to_json, json_to_csv, json_to_toml, json_to_xml, json_to_yaml, toml_to_json,
        xml_to_json, yaml_to_json,
    },
    format_json, minify_json, query_jsonpath,
};
use oxidekit_regex::{RegexFlags, evaluate_regex};
use std::time::Instant;

/// Executes a validated typed transformation pipeline identically for GUI and CLI.
pub fn execute_pipeline(
    spec: &PipelineSpec,
    input: &str,
    limits: &SecurityLimits,
    cancel: &CancellationToken,
) -> Result<PipelineExecution> {
    validate_pipeline(spec)?;
    let total_start = Instant::now();
    let mut current = StepOutput::Text(input.to_string());
    let mut traces = Vec::with_capacity(spec.steps.len());

    for (idx, step) in spec.steps.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(OxideError::Cancelled);
        }
        let step_start = Instant::now();
        let input_bytes = current.as_bytes().len();
        let (next, warning) = run_step(step, current, limits)?;
        let output_bytes = next.as_bytes().len();
        let preview = {
            let txt = next.as_text_lossy();
            if txt.chars().count() > 280 {
                let p: String = txt.chars().take(280).collect();
                format!("{p}...")
            } else {
                txt
            }
        };
        traces.push(StepTrace {
            index: idx,
            kind: step.kind,
            elapsed_us: step_start.elapsed().as_micros(),
            input_bytes,
            output_bytes,
            preview,
            warning,
        });
        current = next;
    }

    Ok(PipelineExecution {
        final_output: current.as_text_lossy(),
        traces,
        total_elapsed_us: total_start.elapsed().as_micros(),
    })
}

fn run_step(
    step: &PipelineStepSpec,
    input: StepOutput,
    limits: &SecurityLimits,
) -> Result<(StepOutput, Option<String>)> {
    let text = || input.as_text_lossy();
    let bytes = || input.as_bytes().to_vec();
    match step.kind {
        StepKind::Base64Encode => Ok((
            StepOutput::Text(base64_encode(&bytes(), Base64Variant::Standard)),
            None,
        )),
        StepKind::Base64Decode => Ok((
            StepOutput::Bytes(base64_decode(&text(), Base64Variant::Standard)?),
            None,
        )),
        StepKind::Base64UrlEncode => Ok((
            StepOutput::Text(base64_encode(&bytes(), Base64Variant::UrlSafeNoPad)),
            None,
        )),
        StepKind::Base64UrlDecode => Ok((
            StepOutput::Bytes(base64_decode(&text(), Base64Variant::UrlSafeNoPad)?),
            None,
        )),
        StepKind::UrlEncode => Ok((StepOutput::Text(url_encode_component(&text())), None)),
        StepKind::UrlDecode => Ok((StepOutput::Text(url_decode(&text(), true)?), None)),
        StepKind::HexEncode => Ok((StepOutput::Text(hex_encode(&bytes(), false)), None)),
        StepKind::HexDecode => Ok((StepOutput::Bytes(hex_decode(&text())?), None)),
        StepKind::TrimWhitespace => Ok((
            StepOutput::Text(normalize_whitespace(&text(), true, true)),
            None,
        )),
        StepKind::JsonFormat => Ok((
            StepOutput::Text(format_json(&text(), 2, limits)?.output),
            None,
        )),
        StepKind::JsonMinify => Ok((StepOutput::Text(minify_json(&text(), limits)?.output), None)),
        StepKind::JsonPathQuery => {
            let query = step.params.get("query").map(String::as_str).unwrap_or("$");
            Ok((
                StepOutput::Text(query_jsonpath(&text(), query, limits)?),
                None,
            ))
        }
        StepKind::JsonToYaml => {
            let res = json_to_yaml(&text(), limits)?;
            Ok((StepOutput::Text(res.output), join_warnings(res.warnings)))
        }
        StepKind::YamlToJson => {
            let res = yaml_to_json(&text(), limits)?;
            Ok((StepOutput::Text(res.output), join_warnings(res.warnings)))
        }
        StepKind::JsonToToml => {
            let res = json_to_toml(&text(), limits)?;
            Ok((StepOutput::Text(res.output), join_warnings(res.warnings)))
        }
        StepKind::TomlToJson => {
            let res = toml_to_json(&text(), limits)?;
            Ok((StepOutput::Text(res.output), join_warnings(res.warnings)))
        }
        StepKind::JsonToCsv => {
            let res = json_to_csv(&text(), limits)?;
            Ok((StepOutput::Text(res.output), join_warnings(res.warnings)))
        }
        StepKind::CsvToJson => {
            let res = csv_to_json(&text(), limits)?;
            Ok((StepOutput::Text(res.output), join_warnings(res.warnings)))
        }
        StepKind::JsonToXml => {
            let res = json_to_xml(&text(), limits)?;
            Ok((StepOutput::Text(res.output), join_warnings(res.warnings)))
        }
        StepKind::XmlToJson => {
            let res = xml_to_json(&text(), limits)?;
            Ok((StepOutput::Text(res.output), join_warnings(res.warnings)))
        }
        StepKind::RegexReplace => {
            let pattern = step.params.get("pattern").map(String::as_str).unwrap_or("");
            let rep = step
                .params
                .get("replacement")
                .map(String::as_str)
                .unwrap_or("");
            let res = evaluate_regex(
                pattern,
                &text(),
                Some(rep),
                &RegexFlags::default_interactive(),
                limits,
            )?;
            Ok((StepOutput::Text(res.replaced.unwrap_or_default()), None))
        }
        StepKind::SortLines => Ok((StepOutput::Text(sort_lines(&text(), false, true)), None)),
        StepKind::DedupLines => Ok((StepOutput::Text(deduplicate_lines(&text(), true)), None)),
        StepKind::Uppercase => Ok((
            StepOutput::Text(convert_case(&text(), CaseStyle::Upper)),
            None,
        )),
        StepKind::Lowercase => Ok((
            StepOutput::Text(convert_case(&text(), CaseStyle::Lower)),
            None,
        )),
        StepKind::HashSha256 => Ok((
            StepOutput::Text(hash_bytes(&bytes(), HashAlgorithm::Sha256)),
            None,
        )),
        StepKind::HashBlake3 => Ok((
            StepOutput::Text(hash_bytes(&bytes(), HashAlgorithm::Blake3)),
            None,
        )),
    }
}

fn join_warnings(warnings: Vec<String>) -> Option<String> {
    if warnings.is_empty() {
        None
    } else {
        Some(warnings.join(" | "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_base64_json_jsonpath_csv_pipeline() {
        let json = r#"{"items":[{"id":1,"name":"Ada"},{"id":2,"name":"Grace"}]}"#;
        let b64 = base64_encode(json.as_bytes(), Base64Variant::Standard);
        let spec = PipelineSpec {
            name: "Demo".into(),
            description: String::new(),
            steps: vec![
                PipelineStepSpec::new(StepKind::Base64Decode),
                PipelineStepSpec::new(StepKind::JsonPathQuery).with_param("query", "$.items[*]"),
                PipelineStepSpec::new(StepKind::JsonToCsv),
            ],
        };
        let res = execute_pipeline(
            &spec,
            &b64,
            &SecurityLimits::default(),
            &CancellationToken::new(),
        )
        .unwrap();
        assert_eq!(res.traces.len(), 3);
        assert!(res.final_output.contains("id,name"));
        assert!(res.final_output.contains("Grace"));
    }
}
