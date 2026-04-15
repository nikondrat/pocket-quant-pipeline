use anyhow::Result;
use clap::Parser;
use pocket_quant_adapters::StubBackend;
use pocket_quant_core::{init_report, run_pipeline, PipelineConfig};

#[derive(Parser)]
#[command(name = "pocket-quant")]
#[command(about = "Автономный research-pipeline: discovery → ideas → SQL → summary → quant → (lua)")]
struct Args {
    #[arg(long)]
    max_cycles: Option<u32>,

    #[arg(long)]
    ticker_for_lua: Option<String>,

    #[arg(long, default_value = "qwen3.5:9b")]
    model: String,

    #[arg(long)]
    output_dir: Option<std::path::PathBuf>,

    #[arg(long)]
    no_lua: bool,

    #[arg(long)]
    from_sql: Option<String>,

    #[arg(long)]
    data_context: Option<String>,

    #[arg(long)]
    data_context_file: Option<std::path::PathBuf>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args = Args::parse();

    let backend = StubBackend::default();

    let cfg = PipelineConfig {
        max_cycles: args.max_cycles,
        max_discovery_iterations: 15,
        max_exploration_iterations: 5,
        model: Some(args.model),
        output_dir: args.output_dir.clone(),
        ticker_for_lua: args.ticker_for_lua,
        no_lua: args.no_lua,
        from_sql: args.from_sql,
        data_context: args.data_context,
        data_context_file: args.data_context_file,
    };

    if let Some(ref dir) = cfg.output_dir {
        init_report(dir)?;
    }

    tracing::info!(
        "Pipeline (stub): max_cycles={:?}, output_dir={:?}",
        cfg.max_cycles,
        cfg.output_dir
    );

    match run_pipeline(&backend, &cfg).await {
        Ok(()) => Ok(()),
        Err(e) => {
            if let Some(ref d) = cfg.output_dir {
                let _ = pocket_quant_core::report::append_report_error(d, &format!("{e:#}"));
            }
            eprintln!("Error: {e:#}");
            Err(e)
        }
    }
}
