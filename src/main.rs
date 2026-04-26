use std::str::FromStr;

use anyhow::Context;
use clap::{Parser, Subcommand};
use solana_sdk::commitment_config::CommitmentLevel;
use solana_sdk::pubkey::Pubkey;

use solana_slot_diff::{display, DiffEngine};

const DEFAULT_RPC: &str = "https://api.mainnet-beta.solana.com";

#[derive(Parser)]
#[command(
    name = "solana-slot-diff",
    version,
    about = "Cross-slot account state diff tool for Solana"
)]
struct Cli {
    /// RPC endpoint URL
    #[arg(long, short, default_value = DEFAULT_RPC, env = "SOLANA_RPC_URL")]
    rpc: String,

    /// Commitment level
    #[arg(long, default_value = "confirmed")]
    commitment: String,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Diff one or more accounts between two slots
    Diff {
        /// Starting slot (inclusive)
        #[arg(long)]
        from: u64,

        /// Ending slot (inclusive)
        #[arg(long)]
        to: u64,

        /// Account pubkeys to diff (space-separated, or repeat --account)
        #[arg(long = "account", short = 'a', required = true, num_args = 1..)]
        accounts: Vec<String>,

        /// Output JSON instead of human-readable text
        #[arg(long)]
        json: bool,

        /// Also print unchanged accounts
        #[arg(long)]
        all: bool,
    },

    /// Diff a single account between two slots (shorthand)
    Account {
        /// Account pubkey
        pubkey: String,

        /// Starting slot
        #[arg(long)]
        from: u64,

        /// Ending slot
        #[arg(long)]
        to: u64,

        /// Output JSON
        #[arg(long)]
        json: bool,
    },

    /// Print the current slot number
    Slot,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    let commitment = parse_commitment(&cli.commitment)
        .context("unknown commitment level; use confirmed, finalized, or processed")?;

    let engine = DiffEngine::new(&cli.rpc, commitment);

    match cli.command {
        Command::Slot => {
            let slot = engine.current_slot().await?;
            println!("{}", slot);
        }

        Command::Account { pubkey, from, to, json } => {
            let pk = Pubkey::from_str(&pubkey)
                .with_context(|| format!("invalid pubkey: {pubkey}"))?;
            let result = engine.diff_accounts(&[pk], from, to).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&result)?);
            } else {
                display::print_result(&result, true);
            }
        }

        Command::Diff { from, to, accounts, json, all } => {
            let pubkeys: Vec<Pubkey> = accounts
                .iter()
                .map(|s| {
                    Pubkey::from_str(s)
                        .with_context(|| format!("invalid pubkey: {s}"))
                })
                .collect::<anyhow::Result<_>>()?;

            let result = engine.diff_accounts(&pubkeys, from, to).await?;

            if json {
                println!("{}", serde_json::to_string_pretty(&result)?);
            } else {
                display::print_result(&result, all);
            }
        }
    }

    Ok(())
}

fn parse_commitment(s: &str) -> Option<CommitmentLevel> {
    match s {
        "processed" => Some(CommitmentLevel::Processed),
        "confirmed" => Some(CommitmentLevel::Confirmed),
        "finalized" => Some(CommitmentLevel::Finalized),
        _ => None,
    }
}