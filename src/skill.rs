use std::fs;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use thiserror::Error;

pub const SKILL_DIR_NAME: &str = "elenchus";
pub const SKILL_FILE_NAME: &str = "SKILL.md";
pub const EMBEDDED_SKILL_MD: &str = include_str!("../skills/elenchus/SKILL.md");

#[derive(Debug, Error)]
pub enum SkillError {
    #[error(
        "Could not determine home directory (set `HOME` or `USERPROFILE`, or pass `--dir <skills-dir>`)."
    )]
    HomeDirNotFound,

    #[error("Empty input for `dir` is not allowed.")]
    EmptyDir,

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Args)]
pub struct InstallArgs {
    /// Target agent harness(es); repeatable or comma-separated (omit to refresh existing or install defaults)
    #[arg(long, value_enum, value_delimiter = ',', num_args = 1..)]
    pub harness: Vec<Harness>,
    /// Custom skills root directory (installs `<dir>/elenchus/SKILL.md`)
    #[arg(long, num_args = 1..)]
    pub dir: Vec<PathBuf>,
}

#[derive(Debug, Args)]
#[group(id = "skill_target", required = true, multiple = true)]
pub struct UninstallArgs {
    /// Target agent harness(es); repeatable or comma-separated (required unless --dir is passed)
    #[arg(long, value_enum, value_delimiter = ',', num_args = 1.., group = "skill_target")]
    pub harness: Vec<Harness>,
    /// Custom skills root directory (removes `<dir>/elenchus/SKILL.md`)
    #[arg(long, num_args = 1.., group = "skill_target")]
    pub dir: Vec<PathBuf>,
}

/// Supported agent harnesses for installing/uninstalling the embedded Elenchus skill.
///
/// Harnesses that natively scan the cross-tool standard `~/.agents/skills` install
/// there exclusively to prevent duplicate skill discovery across harnesses.
/// Only harnesses that do not scan `~/.agents/skills` use their native directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Harness {
    /// Open Agent Skills standard (`~/.agents/skills/elenchus`)
    Agents,
    /// Google Antigravity (scans `~/.agents/skills/elenchus`)
    Antigravity,
    /// Claude Code (uses `~/.claude/skills/elenchus`)
    Claude,
    /// OpenAI Codex (scans `~/.agents/skills/elenchus`)
    Codex,
    /// DeepSeek Harness (scans `~/.agents/skills/elenchus`)
    #[value(name = "deepseek-harness", alias = "dsh")]
    DeepseekHarness,
    /// Pi coding agent (scans `~/.agents/skills/elenchus`)
    Pi,
}

impl Harness {
    pub const ALL: &[Self] = &[
        Self::Agents,
        Self::Antigravity,
        Self::Claude,
        Self::Codex,
        Self::DeepseekHarness,
        Self::Pi,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Agents => "agents",
            Self::Antigravity => "antigravity",
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::DeepseekHarness => "deepseek-harness",
            Self::Pi => "pi",
        }
    }

    fn skills_root_segments(self) -> &'static [&'static str] {
        match self {
            Self::Agents | Self::Antigravity | Self::Codex | Self::DeepseekHarness | Self::Pi => {
                &[".agents", "skills"]
            }
            Self::Claude => &[".claude", "skills"],
        }
    }

    fn shadow_root_segments(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Antigravity => Some(&[".gemini", "config", "skills"]),
            Self::Codex => Some(&[".codex", "skills"]),
            Self::DeepseekHarness => Some(&[".dsh", "skills"]),
            Self::Pi => Some(&[".pi", "agent", "skills"]),
            Self::Agents | Self::Claude => None,
        }
    }

    /// Whether a fresh zero-arg `skill-install` should install for this harness under `home`.
    fn auto_install_on_fresh_home(self, home: &Path) -> bool {
        match self {
            Self::Agents => true,
            Self::Claude => home.join(".claude").is_dir(),
            Self::Antigravity | Self::Codex | Self::DeepseekHarness | Self::Pi => false,
        }
    }

    pub fn skill_dir(self, home: &Path) -> PathBuf {
        join_segments(home, self.skills_root_segments()).join(SKILL_DIR_NAME)
    }

    pub fn shadow_skill_file(self, home: &Path) -> Option<PathBuf> {
        self.shadow_root_segments().map(|segs| {
            join_segments(home, segs)
                .join(SKILL_DIR_NAME)
                .join(SKILL_FILE_NAME)
        })
    }
}

fn join_segments(base: &Path, segments: &[&str]) -> PathBuf {
    let mut path = base.to_path_buf();
    for seg in segments {
        path.push(seg);
    }
    path
}

pub fn resolve_home_dir() -> Result<PathBuf, SkillError> {
    #[cfg(target_os = "windows")]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return Ok(PathBuf::from(profile));
        }
        if let (Some(drive), Some(path)) = (
            std::env::var_os("HOMEDRIVE").filter(|v| !v.is_empty()),
            std::env::var_os("HOMEPATH").filter(|v| !v.is_empty()),
        ) {
            let mut full = drive;
            full.push(path);
            return Ok(PathBuf::from(full));
        }
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(home));
    }
    Err(SkillError::HomeDirNotFound)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTarget {
    pub skill_dir: PathBuf,
    pub labels: Vec<String>,
}

impl ResolvedTarget {
    pub fn skill_file(&self) -> PathBuf {
        self.skill_dir.join(SKILL_FILE_NAME)
    }
}

pub fn resolve_targets(
    harnesses: &[Harness],
    custom_dirs: &[PathBuf],
    home: Option<&Path>,
) -> Result<Vec<ResolvedTarget>, SkillError> {
    let mut targets = Vec::new();

    if !harnesses.is_empty() {
        let home_dir = match home {
            Some(p) => p.to_path_buf(),
            None => resolve_home_dir()?,
        };
        for &harness in harnesses {
            push_target(
                &mut targets,
                harness.skill_dir(&home_dir),
                harness.display_name().to_string(),
            );
        }
    }

    for root in custom_dirs {
        if root.as_os_str().is_empty() {
            return Err(SkillError::EmptyDir);
        }
        push_target(&mut targets, root.join(SKILL_DIR_NAME), "--dir".to_string());
    }

    Ok(targets)
}

fn push_target(targets: &mut Vec<ResolvedTarget>, skill_dir: PathBuf, label: String) {
    if let Some(existing) = targets.iter_mut().find(|t| t.skill_dir == skill_dir) {
        if !existing.labels.contains(&label) {
            existing.labels.push(label);
        }
    } else {
        targets.push(ResolvedTarget {
            skill_dir,
            labels: vec![label],
        });
    }
}

pub fn discover_installed_targets(home: &Path) -> Vec<ResolvedTarget> {
    let mut targets = Vec::new();
    for &harness in Harness::ALL {
        let dir = harness.skill_dir(home);
        if dir.join(SKILL_FILE_NAME).symlink_metadata().is_ok() {
            push_target(&mut targets, dir, harness.display_name().to_string());
        }
    }
    // Keep only the canonical first label (e.g. `agents`) for each discovered directory.
    for target in &mut targets {
        target.labels.truncate(1);
    }
    targets
}

pub fn default_home_targets(home: &Path) -> Vec<ResolvedTarget> {
    let mut targets = Vec::new();
    for &harness in Harness::ALL {
        if harness.auto_install_on_fresh_home(home) {
            push_target(
                &mut targets,
                harness.skill_dir(home),
                harness.display_name().to_string(),
            );
        }
    }
    targets
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadowWarning {
    pub harness: &'static str,
    pub path: PathBuf,
}

pub fn find_shadow_copies(harnesses: &[Harness], home: &Path) -> Vec<ShadowWarning> {
    let mut warnings = Vec::new();
    for &harness in harnesses {
        let Some(shadow_file) = harness.shadow_skill_file(home) else {
            continue;
        };
        if shadow_file.symlink_metadata().is_ok()
            && !warnings
                .iter()
                .any(|w: &ShadowWarning| w.path == shadow_file)
        {
            warnings.push(ShadowWarning {
                harness: harness.display_name(),
                path: shadow_file,
            });
        }
    }
    warnings
}

fn harnesses_for_dirs(skill_dirs: &[PathBuf], home: &Path) -> Vec<Harness> {
    Harness::ALL
        .iter()
        .copied()
        .filter(|h| {
            let dir = h.skill_dir(home);
            skill_dirs.iter().any(|d| d == &dir)
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallOutcome {
    Installed,
    Updated,
    UpToDate,
}

pub fn install_to_dir(skill_dir: &Path) -> Result<(PathBuf, InstallOutcome), SkillError> {
    let skill_file = skill_dir.join(SKILL_FILE_NAME);
    let existed = match skill_file.symlink_metadata() {
        Ok(meta) => {
            if meta.file_type().is_file()
                && fs::read_to_string(&skill_file)
                    .is_ok_and(|existing| existing == EMBEDDED_SKILL_MD)
            {
                return Ok((skill_file, InstallOutcome::UpToDate));
            }
            true
        }
        Err(_) => false,
    };

    fs::create_dir_all(skill_dir)?;
    let tmp_file = skill_dir.join(format!(".{SKILL_FILE_NAME}.tmp.{}", std::process::id()));
    fs::write(&tmp_file, EMBEDDED_SKILL_MD)?;
    fs::rename(&tmp_file, &skill_file)?;
    let outcome = if existed {
        InstallOutcome::Updated
    } else {
        InstallOutcome::Installed
    };
    Ok((skill_file, outcome))
}

pub fn uninstall_from_dir(skill_dir: &Path) -> Result<bool, SkillError> {
    let skill_file = skill_dir.join(SKILL_FILE_NAME);
    if skill_file.symlink_metadata().is_err() {
        return Ok(false);
    }
    fs::remove_file(&skill_file)?;
    let _ = fs::remove_dir(skill_dir);
    Ok(true)
}

pub fn install(args: &InstallArgs) -> Result<(), SkillError> {
    if args.harness.is_empty() && args.dir.is_empty() {
        return auto_install_or_refresh();
    }

    let home = if args.harness.is_empty() {
        None
    } else {
        Some(resolve_home_dir()?)
    };
    let targets = resolve_targets(&args.harness, &args.dir, home.as_deref())?;
    let mut touched_home_dirs = Vec::new();

    for target in &targets {
        let (path, outcome) = install_to_dir(&target.skill_dir)?;
        print_outcome(outcome, &path, &target.labels);
        if home.is_some() {
            touched_home_dirs.push(target.skill_dir.clone());
        }
    }

    if let Some(home_dir) = home.as_deref() {
        for sibling in discover_installed_targets(home_dir) {
            if targets.iter().any(|t| t.skill_dir == sibling.skill_dir) {
                continue;
            }
            let (path, outcome) = install_to_dir(&sibling.skill_dir)?;
            if outcome != InstallOutcome::UpToDate {
                print_outcome(outcome, &path, &sibling.labels);
                touched_home_dirs.push(sibling.skill_dir);
            }
        }
        warn_shadows_for_dirs(&touched_home_dirs, home_dir);
    }

    Ok(())
}

fn auto_install_or_refresh() -> Result<(), SkillError> {
    let home_dir = resolve_home_dir()?;
    let installed = discover_installed_targets(&home_dir);
    let targets = if installed.is_empty() {
        default_home_targets(&home_dir)
    } else {
        installed
    };

    let touched_dirs: Vec<PathBuf> = targets.iter().map(|t| t.skill_dir.clone()).collect();
    for target in &targets {
        let (path, outcome) = install_to_dir(&target.skill_dir)?;
        print_outcome(outcome, &path, &target.labels);
    }
    warn_shadows_for_dirs(&touched_dirs, &home_dir);
    Ok(())
}

pub fn uninstall(args: &UninstallArgs) -> Result<(), SkillError> {
    let home = if args.harness.is_empty() {
        None
    } else {
        Some(resolve_home_dir()?)
    };
    let targets = resolve_targets(&args.harness, &args.dir, home.as_deref())?;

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
        for warning in find_shadow_copies(&args.harness, home_dir) {
            eprintln!(
                "Note: harness-specific copy still exists at {} ({}).",
                warning.path.display(),
                warning.harness
            );
        }
    }

    Ok(())
}

fn print_outcome(outcome: InstallOutcome, path: &Path, labels: &[String]) {
    let verb = match outcome {
        InstallOutcome::Installed => "Installed",
        InstallOutcome::Updated => "Updated",
        InstallOutcome::UpToDate => "Up to date",
    };
    println!("{verb}: {} ({})", path.display(), labels.join(", "));
}

fn warn_shadows_for_dirs(skill_dirs: &[PathBuf], home_dir: &Path) {
    let relevant = harnesses_for_dirs(skill_dirs, home_dir);
    for warning in find_shadow_copies(&relevant, home_dir) {
        eprintln!(
            "Warning: existing copy at {} may shadow `~/.agents/skills/elenchus` in {}; remove it if outdated.",
            warning.path.display(),
            warning.harness
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_harnesses_constant_covers_every_variant() {
        for &h in Harness::ALL {
            let expected = match h {
                Harness::Agents
                | Harness::Antigravity
                | Harness::Claude
                | Harness::Codex
                | Harness::DeepseekHarness
                | Harness::Pi => true,
            };
            assert!(expected);
        }
        assert_eq!(
            Harness::ALL.len(),
            <Harness as ValueEnum>::value_variants().len()
        );
    }

    #[test]
    fn embedded_skill_md_has_valid_frontmatter() {
        assert_eq!(EMBEDDED_SKILL_MD.lines().next(), Some("---"));
        assert!(EMBEDDED_SKILL_MD.contains("name: elenchus"));
    }

    #[test]
    fn standard_harnesses_deduplicate_to_agents_skills() {
        let home = PathBuf::from("/fake/home");
        let targets = resolve_targets(
            &[
                Harness::Codex,
                Harness::Antigravity,
                Harness::DeepseekHarness,
                Harness::Pi,
                Harness::Agents,
                Harness::Claude,
            ],
            &[],
            Some(&home),
        )
        .unwrap();

        assert_eq!(targets.len(), 2);
        assert_eq!(
            targets[0].skill_dir,
            home.join(".agents").join("skills").join("elenchus")
        );
        assert_eq!(
            targets[0].labels,
            vec!["codex", "antigravity", "deepseek-harness", "pi", "agents"]
        );
        assert_eq!(
            targets[1].skill_dir,
            home.join(".claude").join("skills").join("elenchus")
        );
        assert_eq!(targets[1].labels, vec!["claude"]);
    }

    #[test]
    fn install_outcome_tracks_install_up_to_date_and_update() {
        let dir =
            std::env::temp_dir().join(format!("elenchus_skill_unit_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let skill_dir = dir.join("elenchus");

        let (path, outcome) = install_to_dir(&skill_dir).unwrap();
        assert_eq!(outcome, InstallOutcome::Installed);
        assert_eq!(fs::read_to_string(&path).unwrap(), EMBEDDED_SKILL_MD);

        let (_, outcome) = install_to_dir(&skill_dir).unwrap();
        assert_eq!(outcome, InstallOutcome::UpToDate);

        fs::write(&path, "outdated skill").unwrap();
        let (_, outcome) = install_to_dir(&skill_dir).unwrap();
        assert_eq!(outcome, InstallOutcome::Updated);
        assert_eq!(fs::read_to_string(&path).unwrap(), EMBEDDED_SKILL_MD);

        let _ = fs::remove_dir_all(&dir);
    }
}
