use clap::Parser;
use std::{
    io::{self, IsTerminal, Read, Write},
    os::unix::fs::OpenOptionsExt,
    process::ExitCode,
};
use unleech::{
    cli::*,
    doctor::{SystemRunner, doctor},
    *,
};
fn main() -> ExitCode {
    let json = std::env::args_os().any(|a| a == "--json");
    let result = match Cli::try_parse() {
        Ok(cli) => run(cli),
        Err(e) if !e.use_stderr() => {
            print!("{e}");
            return ExitCode::SUCCESS;
        }
        Err(e) => Err(Error::Invalid(e.to_string())),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({"schema_version":1,"operation":"error","error":{"message":e.to_string()}})
                )
            } else {
                eprintln!("unleech: {}", e.to_string().escape_debug())
            }
            ExitCode::from(2)
        }
    }
}
fn ask(msg: &str) -> Result<String> {
    print!("{msg}");
    io::stdout().flush()?;
    let mut s = String::new();
    if io::stdin().read_line(&mut s)? == 0 {
        return Ok("q".into());
    }
    Ok(s.trim().into())
}
fn tty() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}
fn run(cli: Cli) -> Result<bool> {
    let ctx = Context::current()?;
    if let Some(cmd) = cli.command {
        return execute(&ctx, cmd, cli.json);
    }
    if cli.json || !tty() {
        return Err(Error::Invalid("choose scan, clean or doctor".into()));
    }
    loop {
        println!(
            "\nUnleech  ·  {:?}  ·  30 days or older\n  1  Scan old caches\n  2  Review and clean\n  3  Doctor\n  4  Restore a batch\n  5  Permanently purge a batch\n  6  Discover disk usage\n  7  Review system storage\n  q  Quit",
            ctx.platform
        );
        let command = match ask("Choose [1/2/3/4/5/6/7/q]: ")?.as_str() {
            "q" | "Q" => return Ok(true),
            "1" | "" => Command::Scan(ScanArgs {
                provider: vec![],
                min_age_days: 30,
                local_only: false,
                limit: None,
                policy: None,
            }),
            "2" => {
                let mut plan = scan(&ctx, &[], 30)?;
                show(&plan, false);
                if plan.candidates.is_empty() {
                    continue;
                }
                let choice = ask("Provider IDs, comma separated (all or Enter to cancel): ")?;
                if choice.is_empty() || choice == "q" {
                    continue;
                }
                if choice != "all" {
                    let ids: Vec<_> = choice.split(',').map(str::trim).collect();
                    if ids
                        .iter()
                        .any(|id| !plan.providers.iter().any(|p| p.id == *id))
                    {
                        println!("Unknown provider. Cancelled.");
                        continue;
                    }
                    plan.candidates
                        .retain(|c| ids.contains(&c.provider.as_str()));
                }
                review(&ctx, plan, false, false, false)?;
                continue;
            }
            "7" => Command::Discover {
                system: true,
                top: 10,
                policy: None,
            },
            "6" => Command::Discover {
                system: false,
                top: 10,
                policy: None,
            },
            "3" => Command::Doctor,
            action @ ("4" | "5") => {
                let ids = recovery::history(&ctx)?;
                if ids.is_empty() {
                    println!("No recovery batches.");
                    continue;
                }
                for (i, id) in ids.iter().enumerate() {
                    println!("{}  {}", i + 1, id)
                }
                let Ok(n) = ask("Batch number (Enter cancels): ")?.parse::<usize>() else {
                    continue;
                };
                let Some(id) = n.checked_sub(1).and_then(|i| ids.get(i)) else {
                    continue;
                };
                let args = RecoveryArgs {
                    batch_id: id.clone(),
                    dry_run: false,
                    yes: false,
                };
                if action == "4" {
                    Command::Undo(args)
                } else {
                    Command::Purge(args)
                }
            }
            _ => continue,
        };
        execute(&ctx, command, false)?;
    }
}
fn issues(items: &[Issue]) {
    for i in items {
        eprintln!(
            "[{:?}] {:?} {}",
            i.provider,
            i.path,
            i.reason.escape_debug()
        )
    }
}
fn show(plan: &Plan, files: bool) {
    for p in &plan.providers {
        println!(
            "{:12} {:>12}  {:>5} files   {}",
            p.id,
            format_bytes(p.bytes),
            p.files,
            p.name
        );
        if let Some(c) = plan.candidates.iter().find(|c| c.provider == p.id) {
            println!("             {}", c.reason);
            if let Some(i) = &c.impact {
                println!("             {} risk · Keep if {}", i.risk, i.keep_if)
            }
        }
    }
    println!("Total logical size   {}", format_bytes(plan.total_bytes));
    if files {
        for c in &plan.candidates {
            println!(
                "  {:>10}   {:>4} days   {:?}",
                format_bytes(c.fingerprint.bytes),
                c.age_days,
                c.path
            )
        }
    }
    issues(&plan.issues)
}
fn execute(ctx: &Context, cmd: Command, json: bool) -> Result<bool> {
    match cmd {
        Command::Discover { system: true, .. } => {
            let report = system::discover(ctx.platform)?;
            if json {
                println!("{}", serde_json::to_string(&report)?)
            } else {
                println!(
                    "System inventory · {} allocated · read only",
                    format_bytes(report.allocated_bytes)
                );
                for l in &report.locations {
                    if l.status == "absent" {
                        continue;
                    }
                    println!(
                        "{:>11}  {}  [{} risk, {}]\n             {} {}",
                        format_bytes(l.allocated_bytes),
                        l.path,
                        l.risk,
                        l.status,
                        l.tradeoff,
                        l.guidance
                    );
                    if let Some(e) = &l.first_issue {
                        eprintln!("{}: {e}", l.path)
                    }
                }
            }
            Ok(report.complete)
        }
        Command::Discover { top, policy, .. } => {
            let report = discovery::discover(
                ctx,
                top,
                policy.as_deref().map(policy::Policy::read).transpose()?,
            )?;
            if json {
                println!("{}", serde_json::to_string(&report)?)
            } else {
                println!(
                    "Home inventory · {} allocated · {} eligible (logical)",
                    format_bytes(report.totals.allocated_bytes),
                    format_bytes(report.totals.eligible_bytes)
                );
                let mut groups = report.categories.iter().collect::<Vec<_>>();
                groups.sort_by_key(|(_, g)| std::cmp::Reverse(g.allocated_bytes));
                for (category, g) in groups {
                    println!(
                        "{category:18} {:>12}   {} files",
                        format_bytes(g.allocated_bytes),
                        g.files
                    )
                }
                println!("\nLargest files by allocated space");
                for f in &report.largest {
                    println!(
                        "{:>11}  {:10} {:?}\n             {}",
                        format_bytes(f.allocated_bytes),
                        f.decision,
                        f.path,
                        f.reason
                    )
                }
                issues(&report.issues);
            }
            Ok(report.issues.is_empty())
        }
        Command::Scan(a) => {
            let plan = scan_selected(ctx, &a)?;
            if json {
                println!("{}", serde_json::to_string(&plan)?)
            } else {
                show(&plan, false)
            }
            Ok(plan.issues.is_empty())
        }
        Command::Doctor => {
            let d = doctor(ctx, &SystemRunner);
            if json {
                println!("{}", serde_json::to_string(&d)?)
            } else {
                for p in &d.providers {
                    println!("{:12} {:10} {}  {}", p.id, p.status, p.path, p.detail)
                }
                for i in &d.integrations {
                    println!(
                        "{}  {} (discovery only)",
                        i.id,
                        if i.detected { "detected" } else { "absent" }
                    )
                }
                for n in d.notes {
                    println!("{n}")
                }
            }
            Ok(!d.providers.iter().any(|p| p.status == "blocked"))
        }
        Command::History => {
            let ids = recovery::history(ctx)?;
            if json {
                println!(
                    "{}",
                    serde_json::json!({"schema_version":1,"operation":"history","batches":ids})
                )
            } else if ids.is_empty() {
                println!("No recovery batches.")
            } else {
                for id in ids {
                    println!("{id}")
                }
            }
            Ok(true)
        }
        Command::Undo(a) => recover(ctx, a, false, json),
        Command::Purge(a) => recover(ctx, a, true, json),
        Command::Clean(a) => {
            let plan = if let Some(path) = a.plan {
                let file = std::fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
                    .open(path)?;
                if !file.metadata()?.is_file() {
                    return Err(Error::Invalid("regular plan file required".into()));
                }
                let mut bytes = vec![];
                file.take(64 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
                if bytes.len() > 64 * 1024 * 1024 {
                    return Err(Error::Invalid("plan exceeds 64 MiB, narrow scan".into()));
                }
                let mut saved: Plan = serde_json::from_slice(&bytes)?;
                let policy = a
                    .scan
                    .policy
                    .as_deref()
                    .map(policy::Policy::read)
                    .transpose()?;
                if saved.policy.is_some() && saved.policy != policy {
                    return Err(Error::Invalid(
                        "supply the same --policy used to generate this plan".into(),
                    ));
                }
                saved.policy = policy;
                saved
            } else {
                scan_selected(ctx, &a.scan)?
            };
            review(ctx, plan, a.dry_run, a.yes, json)
        }
    }
}
fn review(ctx: &Context, mut plan: Plan, dry: bool, yes: bool, json: bool) -> Result<bool> {
    validate_plan(ctx, &mut plan)?;
    if !json {
        show(&plan, true)
    }
    if !dry && !yes {
        if json || !tty() {
            return Err(Error::Invalid(
                "review with --dry-run and explicitly authorize with --yes".into(),
            ));
        }
        if plan.candidates.is_empty() {
            return Ok(plan.issues.is_empty());
        }
        if ask("Move to recovery storage. Disk space remains in use. Type 'yes' to confirm: ")?
            != "yes"
        {
            println!("Cancelled.");
            return Ok(plan.issues.is_empty());
        }
    }
    let report = clean(ctx, plan, dry)?;
    if json {
        println!("{}", serde_json::to_string(&report)?)
    } else {
        if dry {
            println!(
                "Dry run. {} eligible files ({})",
                report.eligible_files,
                format_bytes(report.eligible_bytes)
            )
        } else {
            println!(
                "Stored {} files ({}). No disk space freed.",
                report.removed.len(),
                format_bytes(report.stored_bytes)
            );
            if let Some(id) = &report.batch_id {
                println!("Restore with unleech undo {id} or free space with unleech purge {id}")
            }
        }
        issues(&report.issues[report.plan.issues.len()..])
    }
    Ok(report.issues.is_empty())
}

fn recover(ctx: &Context, a: RecoveryArgs, purge: bool, json: bool) -> Result<bool> {
    if !a.yes && !a.dry_run && (json || !tty()) {
        return Err(Error::Invalid(
            "use --dry-run to review, then --yes to authorize".into(),
        ));
    }
    if !json && !a.yes && !a.dry_run {
        let preview = recovery::recover(ctx, &a.batch_id, purge, true)?;
        for path in &preview.paths {
            println!("{path:?}")
        }
        issues(&preview.issues);
        let action = if purge {
            "Permanently purge"
        } else {
            "Restore"
        };
        if ask(&format!(
            "{action} {} files ({})? Type 'yes' to confirm: ",
            preview.paths.len(),
            format_bytes(preview.bytes)
        ))? != "yes"
        {
            println!("Cancelled.");
            return Ok(true);
        }
    }
    let report = recovery::recover(ctx, &a.batch_id, purge, a.dry_run)?;
    if json {
        println!("{}", serde_json::to_string(&report)?)
    } else {
        if a.dry_run {
            for p in &report.paths {
                println!("{p:?}")
            }
        }
        println!(
            "{}{}  {} files ({})",
            if a.dry_run { "Dry run · " } else { "" },
            report.operation,
            report.paths.len(),
            format_bytes(report.bytes)
        );
        issues(&report.issues)
    }
    Ok(report.issues.is_empty())
}
