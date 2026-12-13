//! `2bec robot-addresses`: the addresses to allow in a firewall. Read only.

use anyhow::Result;
use clap::Args;

use super::Context;
use crate::api::robots::RobotAddresses;
use crate::output::{OutputArgs, Table, or_dash};

#[derive(Args, Debug)]
#[command(after_help = "\
Examples:
  2bec robot-addresses
  2bec robot-addresses --allow-now                 # one address per line, for a script
  2bec robot-addresses --jq '.addresses[] | select(.status == \"planned\")'

The addresses the monitoring robots reach your services from: the list to
allow in a firewall, a WAF or an anti-bot. --allow-now prints what to allow
today, every current address with the failover ones (no robot leaves from
those today; they serve in a major outage). The table adds the planned
addresses with the day they start and the retired ones with the day they
ended. Each is an IPv4 or IPv6 address or a CIDR block. The list is kept by
the platform's team: poll it daily to keep an allowlist in step. Needs
scenarios:read.")]
pub struct RobotAddressesArgs {
    /// Print only the addresses to allow today, one per line
    #[arg(long, conflicts_with_all = ["json", "jq"])]
    allow_now: bool,
    #[command(flatten)]
    output: OutputArgs,
}

pub async fn run(ctx: &Context, args: RobotAddressesArgs) -> Result<()> {
    let r: RobotAddresses = ctx.client()?.get("v2/robot-addresses").await?.json()?;
    if args.output.wants_json() {
        return args.output.print_json(&r);
    }
    if args.allow_now {
        for a in &r.allow_now {
            println!("{a}");
        }
        return Ok(());
    }
    // The notice announces a change: keep it out of the table a script may read.
    if let Some(notice) = &r.notice {
        eprintln!("Notice: {notice}");
    }
    let mut t = Table::new([
        "ADDRESS", "STATUS", "FAILOVER", "FROM", "UNTIL", "GROUP", "ROLE", "NOTE",
    ]);
    for a in &r.addresses {
        t.row([
            a.address.clone(),
            a.status.clone(),
            if a.failover { "yes" } else { "" }.to_string(),
            or_dash(a.from.as_deref()),
            or_dash(a.until.as_deref()),
            or_dash(a.group.as_deref()),
            or_dash(a.role.as_deref()),
            or_dash(a.note.as_deref()),
        ]);
    }
    t.print();
    Ok(())
}
