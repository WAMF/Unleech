use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;
#[derive(Debug, Parser)]
#[command(version, about = "Conservative cache cleanup for humans and agents")]
pub struct Cli {
    #[arg(
        long,
        global = true,
        help = "Emit one versioned JSON document; never prompt"
    )]
    pub json: bool,
    #[command(subcommand)]
    pub command: Option<Command>,
}
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Find old files in known cache locations; does not modify files.
    Scan(ScanArgs),
    /// Preview then remove old known cache files.
    Clean(CleanArgs),
    /// Report supported providers, missing paths and detected tools.
    Doctor,
}
#[derive(Debug, Clone, Args)]
pub struct ScanArgs {
    #[arg(
        long,
        value_delimiter = ',',
        help = "Select provider IDs (default: all supported providers)"
    )]
    pub provider: Vec<String>,
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u32).range(1..=36500))]
    pub min_age_days: u32,
    /// Only include files that can regenerate without downloads.
    #[arg(long)]
    pub local_only: bool,
    /// Keep the largest N eligible files in this scan.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=100000))]
    pub limit: Option<u32>,
}
#[derive(Debug, Args)]
pub struct CleanArgs {
    #[command(flatten)]
    pub scan: ScanArgs,
    #[arg(long)]
    pub dry_run: bool,
    #[arg(
        long,
        short = 'y',
        help = "Authorize deleting the reviewed eligible files"
    )]
    pub yes: bool,
    #[arg(long, conflicts_with_all = ["provider", "min_age_days", "limit", "local_only"], help = "Use a saved JSON scan; revalidate every candidate")]
    pub plan: Option<PathBuf>,
}
