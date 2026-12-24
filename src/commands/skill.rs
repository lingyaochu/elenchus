use std::path::PathBuf;

use elenchus::error::ElenchusError;
use elenchus::skill::{
    Harness, find_shadow_copies, install_to_dir, resolve_home_dir, resolve_targets,
    uninstall_from_dir,
};

pub fn install(harnesses: &[Harness], custom_dirs: &[PathBuf]) -> Result<(), ElenchusError> {
    let home = if harnesses.is_empty() {
        None
    } else {
        Some(resolve_home_dir()?)
    };
    let targets = resolve_targets(harnesses, custom_dirs, home.as_deref())?;

    for target in &targets {
        let installed_path = install_to_dir(&target.skill_dir)?;
        println!(
            "Installed: {} ({})",
            installed_path.display(),
            target.labels.join(", ")
        );
    }

    if let Some(home_dir) = home.as_deref() {
        for warning in find_shadow_copies(harnesses, home_dir) {
            eprintln!(
                "Warning: existing copy at {} may shadow `~/.agents/skills/elenchus` in {}; remove it if outdated.",
                warning.path.display(),
                warning.harness
            );
        }
    }

    Ok(())
}

pub fn uninstall(harnesses: &[Harness], custom_dirs: &[PathBuf]) -> Result<(), ElenchusError> {
    let home = if harnesses.is_empty() {
        None
    } else {
        Some(resolve_home_dir()?)
    };
    let targets = resolve_targets(harnesses, custom_dirs, home.as_deref())?;

    for target in &targets {
        let labels = target.labels.join(", ");
        if uninstall_from_dir(&target.skill_dir)? {
            println!("Removed: {} ({labels})", target.skill_file().display());
        } else {
            println!(
                "Not installed: {} ({labels})",
                target.skill_file().display()
            );
        }
    }

    if let Some(home_dir) = home.as_deref() {
        for warning in find_shadow_copies(harnesses, home_dir) {
            eprintln!(
                "Note: harness-specific copy still exists at {} ({}).",
                warning.path.display(),
                warning.harness
            );
        }
    }

    Ok(())
}
