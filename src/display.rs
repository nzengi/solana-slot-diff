use colored::Colorize;

use crate::types::{AccountDiff, ChangeKind, SlotDiffResult};

/// Print a human-readable summary to stdout.
pub fn print_result(result: &SlotDiffResult, show_unchanged: bool) {
    println!(
        "\n{} slot {} → {}  ({})",
        "diff".bold().cyan(),
        result.from_slot.to_string().yellow(),
        result.to_slot.to_string().yellow(),
        result.rpc_url.dimmed(),
    );

    let s = &result.summary;
    println!(
        "  {} accounts total  ·  {} modified  ·  {} created  ·  {} deleted  ·  {} unchanged",
        s.total_accounts.to_string().bold(),
        s.modified.to_string().yellow(),
        s.created.to_string().green(),
        s.deleted.to_string().red(),
        s.unchanged.to_string().dimmed(),
    );

    let sign = if s.total_lamport_delta >= 0 { "+" } else { "" };
    println!(
        "  lamport delta: {}{}",
        sign,
        format_lamports(s.total_lamport_delta)
            .bold()
            .color(if s.total_lamport_delta >= 0 { "green" } else { "red" }),
    );
    println!();

    for diff in &result.diffs {
        if !show_unchanged && !diff.is_changed() {
            continue;
        }
        print_account_diff(diff);
    }
}

pub fn print_account_diff(diff: &AccountDiff) {
    let (marker, label) = match diff.kind {
        ChangeKind::Modified  => ("~".yellow().bold(),  "modified ".yellow()),
        ChangeKind::Created   => ("+".green().bold(),   "created  ".green()),
        ChangeKind::Deleted   => ("-".red().bold(),     "deleted  ".red()),
        ChangeKind::Unchanged => (" ".normal(),         "unchanged".dimmed()),
    };

    println!("{} {} {}", marker, label, diff.pubkey.bold());

    match diff.kind {
        ChangeKind::Unchanged => {}

        ChangeKind::Created => {
            if let Some(l) = diff.after_lamports {
                println!("    lamports  +{}", format_lamports(l as i128).green());
            }
            if let Some(ref o) = diff.after_owner {
                println!("    owner     {}", o.dimmed());
            }
            if let Some(len) = diff.after_data_len {
                println!("    data      {} bytes", len);
            }
        }

        ChangeKind::Deleted => {
            if let Some(l) = diff.before_lamports {
                println!("    lamports  -{}", format_lamports(l as i128).red());
            }
        }

        ChangeKind::Modified => {
            // lamports
            if diff.before_lamports != diff.after_lamports {
                let sign = if diff.lamport_delta >= 0 { "+" } else { "" };
                println!(
                    "    lamports  {} → {}  ({}{})",
                    format_lamports(diff.before_lamports.unwrap_or(0) as i128).dimmed(),
                    format_lamports(diff.after_lamports.unwrap_or(0) as i128),
                    sign,
                    format_lamports(diff.lamport_delta)
                        .color(if diff.lamport_delta >= 0 { "green" } else { "red" }),
                );
            }
            // owner
            if diff.before_owner != diff.after_owner {
                println!(
                    "    owner     {} → {}",
                    diff.before_owner.as_deref().unwrap_or("-").red(),
                    diff.after_owner.as_deref().unwrap_or("-").green(),
                );
            }
            // executable
            if diff.before_executable != diff.after_executable {
                println!(
                    "    exec      {} → {}",
                    diff.before_executable.unwrap_or(false).to_string().red(),
                    diff.after_executable.unwrap_or(false).to_string().green(),
                );
            }
            // data
            if diff.before_data_hash != diff.after_data_hash {
                let before = diff.before_data_hash.as_deref().unwrap_or("-");
                let after  = diff.after_data_hash.as_deref().unwrap_or("-");
                println!(
                    "    data hash {}  →  {}",
                    &before[..12.min(before.len())].red(),
                    &after[..12.min(after.len())].green(),
                );
                if let (Some(bl), Some(al)) = (diff.before_data_len, diff.after_data_len) {
                    if bl != al {
                        let delta = al as i64 - bl as i64;
                        let sign = if delta >= 0 { "+" } else { "" };
                        println!("    data len  {} → {} ({}{} bytes)", bl, al, sign, delta);
                    }
                }
            }
        }
    }
}

fn format_lamports(lamports: i128) -> String {
    let abs = lamports.unsigned_abs();
    if abs >= 1_000_000_000 {
        format!("{:.4} SOL", abs as f64 / 1_000_000_000.0)
    } else {
        format!("{} lamports", abs)
    }
}