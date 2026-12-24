use elenchus::error::ElenchusError;
use elenchus::review::format_days;
use elenchus::session::UnpackedModules;
use elenchus::util::now_unix_secs;

use crate::commands::AppContext;

pub fn status(ctx: &mut AppContext<'_>) -> Result<(), ElenchusError> {
    let allow_paused = ctx.explicit_id.is_some();
    let (session, _) = ctx.load_active(allow_paused)?;
    ctx.print_turn(&session, true);
    Ok(())
}

pub fn list(ctx: &AppContext<'_>) -> Result<(), ElenchusError> {
    let now = now_unix_secs();
    let due = ctx.store.due_reviews(now)?;
    if !due.is_empty() {
        println!("Due Reviews ({}):", due.len());
        for (c, st) in &due {
            println!(
                "  {} topic=\"{}\" (R={:.0}%, overdue {}, reps={}, lapses={})",
                c.id,
                c.topic,
                st.retrievability * 100.0,
                format_days(-st.due_in_days),
                c.review.reps,
                c.review.lapses
            );
        }
        println!("  Run `elenchus review` to start the top-priority 1-question cold review.");
        println!();
    }

    let sessions = ctx.store.list()?;
    let all_completed = ctx.store.list_completed()?;
    let unpacked = UnpackedModules::new(&sessions, &all_completed);
    if sessions.is_empty() {
        println!("No active or paused sessions.");
    } else {
        println!("Sessions ({}):", sessions.len());
        for s in &sessions {
            let parent = s
                .parent_id
                .as_deref()
                .map(|p| format!(" parent={p}"))
                .unwrap_or_default();
            let mode = if let Some(target) = &s.review_of {
                format!(" review_of={}", target.session_id)
            } else {
                String::new()
            };
            println!(
                "  {} [{}] track={} phase={} topic=\"{}\"{}{} updated={}",
                s.id,
                s.status,
                s.track,
                s.phase_display(),
                s.topic,
                mode,
                parent,
                s.updated_at
            );
        }
    }

    let unpackable: Vec<_> = all_completed
        .iter()
        .filter(|c| c.pending_count(&unpacked) > 0)
        .take(5)
        .collect();
    if !unpackable.is_empty() {
        println!();
        println!("Unpackable Sealed Modules ({}):", unpackable.len());
        for c in unpackable {
            println!(
                "  {} topic=\"{}\" ({}/{} remaining)",
                c.id,
                c.topic,
                c.pending_count(&unpacked),
                c.sealed.len()
            );
            for item in &c.sealed {
                let mark = c.sealed_mark(item, &unpacked);
                println!("    {} #{}: {}", mark, item.id, item.item);
            }
        }
    }
    if !all_completed.is_empty() {
        println!();
        println!(
            "Completed History: {} session(s) (run `elenchus history` to browse, `elenchus show <id>` for summary).",
            all_completed.len()
        );
    }
    Ok(())
}

pub fn history(
    ctx: &AppContext<'_>,
    limit: usize,
    all: bool,
    query: Option<&str>,
) -> Result<(), ElenchusError> {
    let all_completed = ctx.store.list_completed()?;
    if all_completed.is_empty() {
        println!("No completed sessions.");
        return Ok(());
    }
    let unpacked = UnpackedModules::new(&ctx.store.list()?, &all_completed);

    let cleaned_query = query.map(str::trim).filter(|q| !q.is_empty());

    let matched: Vec<_> = all_completed
        .into_iter()
        .filter(|c| match cleaned_query {
            Some(q) => c.matches_query(q),
            None => true,
        })
        .collect();

    if matched.is_empty() {
        println!(
            "No completed sessions matching \"{}\".",
            cleaned_query.unwrap_or_default()
        );
        return Ok(());
    }

    let total_matched = matched.len();
    let shown_items: Vec<_> = if all {
        matched
    } else {
        matched.into_iter().take(limit).collect()
    };

    let heading_filter = cleaned_query
        .map(|q| format!(" matching \"{q}\""))
        .unwrap_or_default();
    if shown_items.len() < total_matched {
        println!(
            "Completed Sessions{} (showing {} of {}; pass --all for full list):",
            heading_filter,
            shown_items.len(),
            total_matched
        );
    } else {
        println!(
            "Completed Sessions{} ({}):",
            heading_filter,
            shown_items.len()
        );
    }

    for c in &shown_items {
        let relation = if let Some(pid) = &c.parent_id {
            format!(" [subsession of {pid}]")
        } else if let Some(parent_ctx) = &c.unpacked_from {
            format!(" [unpacked from {}]", parent_ctx.from_session_id)
        } else {
            String::new()
        };

        let mut meta = Vec::new();
        if !c.slices.is_empty() {
            meta.push(format!("slices={}", c.slices.len()));
        }
        if !c.sealed.is_empty() {
            meta.push(format!(
                "sealed={}/{}",
                c.pending_count(&unpacked),
                c.sealed.len()
            ));
        }
        if !c.misconceptions.is_empty() {
            meta.push(format!("misconceptions={}", c.misconceptions.len()));
        }
        let meta_str = if meta.is_empty() {
            String::new()
        } else {
            format!(" ({})", meta.join(", "))
        };

        println!(
            "  {} [{}] topic=\"{}\"{}{}",
            c.id, c.completed_at, c.topic, relation, meta_str
        );
        println!("    summary: {}", c.summary);
    }
    println!();
    println!("Inspect full details with: `elenchus show <id>`");
    Ok(())
}

pub fn show(ctx: &mut AppContext<'_>, id: Option<&str>) -> Result<(), ElenchusError> {
    let target_id = id.or(ctx.explicit_id);
    let all_completed = ctx.store.list_completed()?;
    let unpacked = UnpackedModules::new(&ctx.store.list()?, &all_completed);

    if let Some(tid) = target_id {
        ctx.err_ctx.session_id = Some(tid.to_string());
        if let Some(record) = all_completed.iter().find(|c| c.id == tid) {
            println!("{}", record.format_detail(&all_completed, &unpacked));
        } else if let Ok(active) = ctx.store.load(tid) {
            println!("{}", active.format_progress());
        } else {
            return Err(ElenchusError::SessionNotFound {
                id: tid.to_string(),
            });
        }
    } else if let Some(latest) = all_completed.first() {
        ctx.err_ctx.session_id = Some(latest.id.clone());
        println!("{}", latest.format_detail(&all_completed, &unpacked));
    } else {
        return Err(ElenchusError::NoCompletedSession);
    }
    Ok(())
}
