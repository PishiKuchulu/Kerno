//! Repeatable performance benchmark for Kerno's offline intelligence pipeline.
//!
//! Run in release mode:
//!   cargo run --release -p command-app --example bench_intelligence

use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{IntelligenceRoute, RequestSource, UserRequest};
use serde::Deserialize;
use std::time::Instant;

#[derive(Debug, Deserialize)]
struct EvalCorpusFile {
    cases: Vec<EvalCase>,
}

#[derive(Debug, Deserialize)]
struct EvalCase {
    slice: String,
    request: String,
}

fn percentile(sorted: &[u64], pct: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (((sorted.len() - 1) as f64) * pct).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn print_metric(name: &str, samples: &mut [u64]) {
    samples.sort_unstable();
    let p50 = percentile(samples, 0.50);
    let p95 = percentile(samples, 0.95);
    let p99 = percentile(samples, 0.99);
    let max = samples.last().copied().unwrap_or(0);
    println!(
        "  {name:<26} | p50: {p50:>7} us ({:>6.3} ms) | p95: {p95:>7} us ({:>6.3} ms) | p99: {p99:>7} us | max: {max:>7} us",
        (p50 as f64) / 1000.0,
        (p95 as f64) / 1000.0
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let raw = include_str!("../../../data/evaluation/bilingual_eval_corpus.json");
    let corpus: EvalCorpusFile = serde_json::from_str(raw)?;

    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false; // Measure pure deterministic + semantic CPU path
    let app = CommandApplication::initialize_ephemeral(cfg.clone())?;

    let requests: Vec<(String, UserRequest)> = corpus
        .cases
        .iter()
        .map(|c| {
            let req = UserRequest::new(c.request.clone(), RequestSource::TestHarness, None, None)
                .map_err(|e| format!("invalid benchmark fixture: {e}"))?;
            Ok::<_, String>((c.slice.clone(), req))
        })
        .collect::<Result<Vec<_>, _>>()?;

    // Warmup
    for _ in 0..cfg.benchmark.warmup_iterations {
        for (_, req) in &requests {
            let _ = app.interpret_request(req)?;
        }
    }

    let iterations = cfg.benchmark.measured_iterations;
    let mut preprocess_us = Vec::new();
    let mut lang_detect_us = Vec::new();
    let mut normalize_us = Vec::new();
    let mut entity_extract_us = Vec::new();
    let mut fast_nlp_us = Vec::new();
    let mut semantic_us = Vec::new();
    let mut planner_us = Vec::new();
    let mut validation_us = Vec::new();
    let mut fast_path_total_us = Vec::new();
    let mut all_total_us = Vec::new();
    let mut errors = 0usize;

    let wall_start = Instant::now();
    for _ in 0..iterations {
        for (_, req) in &requests {
            match app.interpret_request(req) {
                Ok(res) => {
                    preprocess_us.push(res.metrics.preprocess_us);
                    lang_detect_us.push(res.metrics.language_detect_us);
                    normalize_us.push(res.metrics.normalize_us);
                    entity_extract_us.push(res.metrics.entity_extract_us);
                    fast_nlp_us.push(res.metrics.fast_nlp_us);
                    if res.metrics.semantic_us > 0 {
                        semantic_us.push(res.metrics.semantic_us);
                    }
                    planner_us.push(res.metrics.planner_us);
                    validation_us.push(res.metrics.validation_us);
                    all_total_us.push(res.metrics.total_us);
                    if res.route == IntelligenceRoute::FastNlp {
                        fast_path_total_us.push(res.metrics.total_us);
                    }
                }
                Err(_) => errors += 1,
            }
        }
    }
    let wall_ms = wall_start.elapsed().as_millis();

    let build_mode = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };

    println!("=== Kerno Offline Intelligence Benchmark Report ===");
    println!(
        "Build Mode  : {build_mode} | OS: {} | Arch: {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    println!(
        "Corpus Size : {} fixtures | Warmup: {} | Measured Iterations: {} | Total Runs: {}",
        requests.len(),
        cfg.benchmark.warmup_iterations,
        iterations,
        all_total_us.len()
    );
    println!("Wall Time   : {wall_ms} ms | Errors: {errors}");
    println!("Local LLM   : NOT TESTED (no verified GGUF weights / llama-cli installed locally)");
    println!("--- Per-Stage Latency Breakdown ---");
    print_metric("preprocess", &mut preprocess_us);
    print_metric("language_detect", &mut lang_detect_us);
    print_metric("normalize", &mut normalize_us);
    print_metric("entity_extract", &mut entity_extract_us);
    print_metric("fast_nlp", &mut fast_nlp_us);
    print_metric("semantic_match (when run)", &mut semantic_us);
    print_metric("action_planner", &mut planner_us);
    print_metric("schema_and_plan_validate", &mut validation_us);
    print_metric("FAST_PATH_TOTAL (Route A)", &mut fast_path_total_us);
    print_metric("ALL_REQUESTS_TOTAL", &mut all_total_us);

    let fast_p95_ms = (percentile(&fast_path_total_us, 0.95) as f64) / 1000.0;
    println!(
        "Target Check: Fast NLP Route A p95 = {fast_p95_ms:.3} ms (target < {} ms) -> {}",
        cfg.benchmark.fast_nlp_p95_target_ms,
        if fast_p95_ms < (cfg.benchmark.fast_nlp_p95_target_ms as f64) {
            "PASS"
        } else {
            "FAIL"
        }
    );

    Ok(())
}
