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
    /// Browse a read-only home snapshot with project and application evidence.
    Explore {
        /// Opt in to bounded file content comparisons in visible user folders. Cloud files may download.
        #[arg(long)]
        duplicates: bool,
        #[arg(long,requires="duplicates",value_parser=clap::value_parser!(u64).range(1..))]
        min_bytes: Option<u64>,
    },
    /// Rank home or system storage and explain cleanup decisions without changing files.
    Discover {
        /// Measure fixed system locations, always read-only.
        #[arg(long, conflicts_with_all=["top","policy"])]
        system: bool,
        #[arg(long,default_value_t=20,value_parser=clap::value_parser!(u32).range(1..=1000))]
        top: u32,
        #[arg(long)]
        policy: Option<PathBuf>,
    },
    /// Move reviewed files into recovery storage. Use purge to free disk space.
    Clean(CleanArgs),
    /// Report supported providers, missing paths and detected tools.
    Doctor,
    /// List recovery batch IDs.
    History,
    /// Restore a batch without overwriting existing files.
    Undo(RecoveryArgs),
    /// Permanently delete a stored batch to free space.
    Purge(RecoveryArgs),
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
    /// Restrict eligible caches using a JSON policy file.
    #[arg(long)]
    pub policy: Option<PathBuf>,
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
        help = "Authorize moving the reviewed eligible files"
    )]
    pub yes: bool,
    #[arg(long, conflicts_with_all = ["provider", "min_age_days", "limit", "local_only"], help = "Use a saved JSON scan; revalidate every candidate")]
    pub plan: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct RecoveryArgs {
    pub batch_id: String,
    #[arg(long, conflicts_with = "yes")]
    pub dry_run: bool,
    #[arg(long, short = 'y')]
    pub yes: bool,
}
