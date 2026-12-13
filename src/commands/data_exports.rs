//! `2bec data-exports`: the files of monitoring results a script writes on a
//! schedule and mails, their runs and the file of each run. Read only.

use anyhow::{Result, bail};
use clap::{Args, Subcommand};

use super::Context;
use super::runs::ensure_guid;
use crate::api::data_exports::{DataExport, DataExportDetail, ExportRun, safe_file_name};
use crate::api::page::{Fetch, Page, fetch_items};
use crate::output::{OutputArgs, Table, or_dash, short_time};

#[derive(Args, Debug)]
#[command(after_help = "\
Needs the scope exports:read. 403 data-exports-not-enabled while the data
exports are not opened to the space. Creating, editing, testing and running
an export stay on the administration page.")]
pub struct DataExportsArgs {
    #[command(subcommand)]
    command: DataExportsCommand,
}

#[derive(Subcommand, Debug)]
enum DataExportsCommand {
    /// List the exports by name: cadence, state, recipients and last run
    #[command(after_help = "\
Example:
  2bec data-exports list

State: active, off (switched off by a person) or disabled by the platform
(failing after three failed scheduled runs in a row, key-revoked or
key-expired).")]
    List {
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Show one export: schedule, recipients, key, last run and template
    #[command(after_help = "\
Examples:
  2bec data-exports get 7f3c...
  2bec data-exports get 7f3c... --script > export.js
  2bec data-exports get 7f3c... --jq .parameters")]
    Get {
        /// Export id
        id: String,
        /// Print only the script (JavaScript)
        #[arg(long, conflicts_with_all = ["json", "jq"])]
        script: bool,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// List the runs of an export, newest first (kept 180 days)
    #[command(after_help = "\
Examples:
  2bec data-exports runs 7f3c...
  2bec data-exports runs 7f3c... --all --jq '.[] | select(.status != \"succeeded\")'

Trigger: schedule or resend. Status: succeeded, failed (the script threw or
wrote nothing) or stopped (a limit: time, memory, calls, size). Delivery:
sent, failed or none. FILE says whether the file is still kept (30 days).")]
    Runs {
        /// Export id
        id: String,
        /// How many runs to show at most
        #[arg(long, default_value_t = 50, conflicts_with = "all")]
        limit: u64,
        /// Every run, following the pages to the end
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Show one run with its log
    #[command(after_help = "Example:\n  2bec data-exports run 7f3c... 9a1b...")]
    Run {
        /// Export id
        id: String,
        /// Run id
        run: String,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Download the file a run wrote, exactly as it was mailed
    #[command(after_help = "\
Examples:
  2bec data-exports file 7f3c... 9a1b...               # saved under the file's own name
  2bec data-exports file 7f3c... 9a1b... -o - | head

Without -o the file is saved in the current folder under the name the run
gave it. 404 no-file for a run that wrote none or whose file is no longer
kept (30 days).")]
    File {
        /// Export id
        id: String,
        /// Run id
        run: String,
        /// Destination file; `-` for stdout [default: the file's own name]
        #[arg(long, short = 'o', value_name = "FILE")]
        output: Option<String>,
    },
}

pub async fn run(ctx: &Context, args: DataExportsArgs) -> Result<()> {
    match args.command {
        DataExportsCommand::List { output } => list(ctx, output).await,
        DataExportsCommand::Get { id, script, output } => get(ctx, &id, script, output).await,
        DataExportsCommand::Runs {
            id,
            limit,
            all,
            output,
        } => runs(ctx, &id, limit, all, output).await,
        DataExportsCommand::Run { id, run, output } => one_run(ctx, &id, &run, output).await,
        DataExportsCommand::File { id, run, output } => file(ctx, &id, &run, output).await,
    }
}

async fn list(ctx: &Context, out: OutputArgs) -> Result<()> {
    let page: Page<DataExport> = ctx.client()?.get("v2/data-exports").await?.json()?;
    out.print(&page.items, "No data export", || {
        let mut t = Table::new([
            "ID",
            "NAME",
            "CADENCE",
            "STATE",
            "LAST RUN",
            "STATUS",
            "DELIVERY",
            "RECIPIENTS",
        ]);
        for e in &page.items {
            let last = e.last_run.as_ref();
            t.row([
                e.id.clone(),
                e.name.clone(),
                e.cadence.clone(),
                state(e),
                last.map_or("-".into(), |r| short_time(&r.started_at)),
                last.map_or("-".into(), |r| r.status.clone()),
                last.map_or("-".into(), |r| r.delivery.clone()),
                e.recipients.join(", "),
            ]);
        }
        t
    })
}

/// `disabled (key-revoked)`, or the plain state.
fn state(e: &DataExport) -> String {
    match &e.disabled_reason {
        Some(reason) => format!("{} ({reason})", e.state),
        None => e.state.clone(),
    }
}

async fn get(ctx: &Context, id: &str, script: bool, out: OutputArgs) -> Result<()> {
    ensure_guid("export id", id)?;
    let d: DataExportDetail = ctx
        .client()?
        .get(&format!("v2/data-exports/{id}"))
        .await?
        .json()?;
    if out.wants_json() {
        return out.print_json(&d);
    }
    if script {
        println!("{}", d.script.trim_end());
        return Ok(());
    }
    let e = &d.export;
    println!("Export:      {}", e.id);
    println!("Name:        {}", e.name);
    println!("Description: {}", or_dash(e.description.as_deref()));
    println!("Cadence:     {}", e.cadence);
    println!(
        "State:       {}{}",
        state(e),
        e.disabled_at
            .as_deref()
            .map_or(String::new(), |t| format!(" since {}", short_time(t)))
    );
    println!("Recipients:  {}", or_dash(Some(&e.recipients.join(", "))));
    println!("Language:    {}", e.language);
    println!("Key:         {}", e.key_name);
    println!("Template:    {}", or_dash(d.template.as_deref()));
    println!("Parameters:  {}", or_dash(d.parameters.as_deref()));
    println!(
        "Script:      {} lines (print it with --script)",
        d.script.lines().count()
    );
    println!("Created:     {}", short_time(&e.created_at));
    println!(
        "Updated:     {}",
        e.updated_at.as_deref().map_or("-".into(), short_time)
    );
    match &e.last_run {
        Some(r) => {
            println!(
                "Last run:    {} {}, {} ({} lines, {}), delivery {}",
                r.id,
                short_time(&r.started_at),
                r.status,
                r.lines,
                size(r.bytes),
                r.delivery
            );
            if let Some(err) = &r.error {
                println!("  Error:     {err}");
            }
            if let Some(err) = &r.delivery_error {
                println!("  Delivery:  {err}");
            }
        }
        None => println!("Last run:    -"),
    }
    Ok(())
}

async fn runs(ctx: &Context, id: &str, limit: u64, all: bool, out: OutputArgs) -> Result<()> {
    ensure_guid("export id", id)?;
    if !all && limit == 0 {
        bail!("--limit must be at least 1");
    }
    let fetch = if all { Fetch::All } else { Fetch::Limit(limit) };
    let page = fetch_items::<ExportRun>(
        &ctx.client()?,
        &format!("v2/data-exports/{id}/runs"),
        &[],
        fetch,
    )
    .await?;
    out.print(&page.items, "This export has no run", || {
        let mut t = Table::new([
            "ID", "STARTED", "PERIOD", "TRIGGER", "STATUS", "DURATION", "LINES", "SIZE",
            "DELIVERY", "FILE",
        ]);
        for r in &page.items {
            t.row([
                r.id.clone(),
                short_time(&r.started_at),
                r.period.label.clone(),
                r.trigger.clone(),
                r.status.clone(),
                seconds(r.duration_ms),
                r.lines.to_string(),
                size(r.bytes),
                r.delivery.clone(),
                if r.has_file { "kept" } else { "-" }.to_string(),
            ]);
        }
        t
    })?;
    if !out.wants_json()
        && let Some(total) = page.total
        && (total as usize) > page.items.len()
    {
        eprintln!(
            "Showing {} of {total} runs; use --limit or --all for more",
            page.items.len()
        );
    }
    Ok(())
}

async fn fetch_run(ctx: &Context, id: &str, run: &str) -> Result<ExportRun> {
    ensure_guid("export id", id)?;
    ensure_guid("run id", run)?;
    Ok(ctx
        .client()?
        .get(&format!("v2/data-exports/{id}/runs/{run}"))
        .await?
        .json()?)
}

async fn one_run(ctx: &Context, id: &str, run: &str, out: OutputArgs) -> Result<()> {
    let r = fetch_run(ctx, id, run).await?;
    if out.wants_json() {
        return out.print_json(&r);
    }
    println!("Run:        {}", r.id);
    println!("Export:     {}", r.export);
    println!(
        "Period:     {} ({} to {})",
        r.period.label, r.period.from, r.period.to
    );
    println!("Trigger:    {}", r.trigger);
    println!(
        "Status:     {}{}",
        r.status,
        r.error
            .as_deref()
            .map_or(String::new(), |e| format!(": {e}"))
    );
    println!(
        "Started:    {} ({})",
        short_time(&r.started_at),
        seconds(r.duration_ms)
    );
    println!(
        "Figures:    {} lines, {}, {} API calls",
        r.lines,
        size(r.bytes),
        r.api_calls
    );
    println!(
        "File:       {}{}",
        or_dash(r.file_name.as_deref()),
        match (r.file_name.is_some(), r.has_file) {
            (true, true) => " (kept)",
            (true, false) => " (no longer kept)",
            (false, _) => "",
        }
    );
    println!(
        "Delivery:   {}{}",
        r.delivery,
        r.delivery_error
            .as_deref()
            .map_or(String::new(), |e| format!(": {e}"))
    );
    println!("Recipients: {}", or_dash(Some(&r.recipients.join(", "))));
    if let Some(log) = r.log.as_deref().filter(|l| !l.trim().is_empty()) {
        println!();
        println!("Log");
        for line in log.trim_end().lines() {
            println!("  {line}");
        }
    }
    Ok(())
}

async fn file(ctx: &Context, id: &str, run: &str, output: Option<String>) -> Result<()> {
    ensure_guid("export id", id)?;
    ensure_guid("run id", run)?;
    let target = match output {
        Some(t) => t,
        // The file keeps its own name: ask the run for it.
        None => {
            let r = fetch_run(ctx, id, run).await?;
            match r.file_name.as_deref().and_then(safe_file_name) {
                Some(name) => name,
                None => format!("data-export-{run}"),
            }
        }
    };
    super::download_to(
        &ctx.client()?,
        &format!("v2/data-exports/{id}/runs/{run}/file"),
        &target,
    )
    .await
}

/// Milliseconds as seconds with one decimal.
fn seconds(ms: i64) -> String {
    format!("{:.1}s", ms as f64 / 1000.0)
}

/// Bytes as B, kB or MB.
fn size(bytes: i64) -> String {
    match bytes {
        b if b >= 1_000_000 => format!("{:.1} MB", b as f64 / 1_000_000.0),
        b if b >= 1_000 => format!("{:.1} kB", b as f64 / 1_000.0),
        b => format!("{b} B"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_durations_read_well() {
        assert_eq!(size(512), "512 B");
        assert_eq!(size(20_480), "20.5 kB");
        assert_eq!(size(3_400_000), "3.4 MB");
        assert_eq!(seconds(1234), "1.2s");
    }
}
