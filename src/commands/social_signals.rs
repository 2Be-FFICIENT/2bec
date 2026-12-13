//! `2bec social-signals`: the published editions of the social signals
//! synthesis. Read only: writing and publishing them stay the team's.

use anyhow::{Result, bail};
use clap::{Args, Subcommand};

use super::Context;
use super::runs::ensure_guid;
use crate::api::page::{Fetch, fetch_items};
use crate::api::social_signals::{Edition, EditionListItem};
use crate::output::{OutputArgs, Table, short_time};

#[derive(Args, Debug)]
#[command(after_help = "\
Needs metrics:read. The synthesis is written each week or month over the
social monitoring of the space; only its published editions are listed. 403
social-signals-not-enabled while it is not opened to the space; a credential
whose profile does not see the social scenarios gets an empty list.")]
pub struct SocialSignalsArgs {
    #[command(subcommand)]
    command: SocialSignalsCommand,
}

#[derive(Subcommand, Debug)]
enum SocialSignalsCommand {
    /// List the published editions, newest period first
    #[command(after_help = "\
Examples:
  2bec social-signals list
  2bec social-signals list --all --jq '.[0].id'

A revised edition of a period is published again under the next version.")]
    List {
        /// How many editions to show at most
        #[arg(long, default_value_t = 50, conflicts_with = "all")]
        limit: u64,
        /// Every edition, following the pages to the end
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Show one edition: its figures by source and the deck as text
    #[command(after_help = "\
Examples:
  2bec social-signals get 7f3c...
  2bec social-signals get 7f3c... --annex
  2bec social-signals get 7f3c... --jq .deck

The deck is plain text in the language the edition was written in (French).
--annex adds the detailed annex: one section per signal, with the messages
behind it.")]
    Get {
        /// Edition id
        id: String,
        /// Add the detailed annex as text
        #[arg(long)]
        annex: bool,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Download the deck of an edition, or its detailed annex, as a PDF
    #[command(after_help = "\
Examples:
  2bec social-signals pdf 7f3c... -o signals.pdf
  2bec social-signals pdf 7f3c... --annex -o annex.pdf

The deck is laid out as the page shows it and as its subscribers receive it
by e-mail.")]
    Pdf {
        /// Edition id
        id: String,
        /// Download the detailed annex instead of the deck
        #[arg(long)]
        annex: bool,
        /// Destination file; `-` for stdout [default: social-signals-<id>.pdf]
        #[arg(long, short = 'o', value_name = "FILE")]
        output: Option<String>,
    },
}

pub async fn run(ctx: &Context, args: SocialSignalsArgs) -> Result<()> {
    match args.command {
        SocialSignalsCommand::List { limit, all, output } => list(ctx, limit, all, output).await,
        SocialSignalsCommand::Get { id, annex, output } => get(ctx, &id, annex, output).await,
        SocialSignalsCommand::Pdf { id, annex, output } => {
            ensure_guid("edition id", &id)?;
            let (file, stem) = if annex {
                ("annex.pdf", "social-signals-annex")
            } else {
                ("deck.pdf", "social-signals")
            };
            let target = output.unwrap_or_else(|| format!("{stem}-{id}.pdf"));
            super::download_to(
                &ctx.client()?,
                &format!("v2/social-signals/{id}/{file}"),
                &target,
            )
            .await
        }
    }
}

async fn list(ctx: &Context, limit: u64, all: bool, out: OutputArgs) -> Result<()> {
    if !all && limit == 0 {
        bail!("--limit must be at least 1");
    }
    let fetch = if all { Fetch::All } else { Fetch::Limit(limit) };
    let page =
        fetch_items::<EditionListItem>(&ctx.client()?, "v2/social-signals", &[], fetch).await?;
    out.print(&page.items, "No published edition", || {
        let mut t = Table::new([
            "ID",
            "PERIOD",
            "CADENCE",
            "FIRST DAY",
            "LAST DAY",
            "VERSION",
            "PUBLISHED",
        ]);
        for e in &page.items {
            t.row([
                e.id.clone(),
                e.period.clone(),
                e.cadence.clone(),
                e.first_day.clone(),
                e.last_day.clone(),
                e.version.to_string(),
                e.published_at.as_deref().map_or("-".into(), short_time),
            ]);
        }
        t
    })
}

async fn get(ctx: &Context, id: &str, annex: bool, out: OutputArgs) -> Result<()> {
    ensure_guid("edition id", id)?;
    let query: &[(&str, String)] = if annex {
        &[("include", "annex".to_string())]
    } else {
        &[]
    };
    let e: Edition = ctx
        .client()?
        .get_with(&format!("v2/social-signals/{id}"), query)
        .await?
        .json()?;
    if out.wants_json() {
        return out.print_json(&e);
    }
    println!("Edition:    {}", e.id);
    println!("Title:      {}", e.title);
    println!("Subtitle:   {}", e.subtitle);
    println!(
        "Period:     {} ({}, {} to {})",
        e.period, e.cadence, e.first_day, e.last_day
    );
    println!(
        "Version:    {}{}",
        e.version,
        e.published_at
            .as_deref()
            .map_or(String::new(), |p| format!(", published {}", short_time(p)))
    );
    println!(
        "Size:       {} slides, {} annex sections",
        e.slides, e.annex_sections
    );
    println!(
        "Messages:   {} read, {} counted as signals",
        e.messages_read, e.messages_counted
    );
    if !e.sources.is_empty() {
        println!();
        let mut t = Table::new(["SOURCE", "READ", "COUNTED"]);
        for s in &e.sources {
            t.row([s.source.clone(), s.read.to_string(), s.counted.to_string()]);
        }
        t.print();
    }
    println!();
    println!("{}", e.deck.trim_end());
    if let Some(a) = &e.annex {
        println!();
        println!("{}", a.trim_end());
    }
    Ok(())
}
