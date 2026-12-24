use std::fs;
use std::path::{Path, PathBuf};

use clap::ValueEnum;

use crate::error::ElenchusError;

pub const SKILL_DIR_NAME: &str = "elenchus";
pub const SKILL_FILE_NAME: &str = "SKILL.md";
pub const EMBEDDED_SKILL_MD: &str = include_str!("../skills/elenchus/SKILL.md");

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

    /// Relative path segments under the user's home directory for this harness's skills root.
    fn skills_root_segments(self) -> &'static [&'static str] {
        match self {
            Self::Agents | Self::Antigravity | Self::Codex | Self::DeepseekHarness | Self::Pi => {
                &[".agents", "skills"]
            }
            Self::Claude => &[".claude", "skills"],
        }
    }

    /// Higher-precedence harness-specific skills root that could shadow `~/.agents/skills`.
    fn shadow_root_segments(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Antigravity => Some(&[".gemini", "config", "skills"]),
            Self::Codex => Some(&[".codex", "skills"]),
            Self::DeepseekHarness => Some(&[".dsh", "skills"]),
            Self::Pi => Some(&[".pi", "agent", "skills"]),
            Self::Agents | Self::Claude => None,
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

pub fn resolve_home_dir() -> Result<PathBuf, ElenchusError> {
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
    Err(ElenchusError::HomeDirNotFound)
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

/// Resolve and deduplicate skill directories from explicit `--harness` and `--dir` inputs.
pub fn resolve_targets(
    harnesses: &[Harness],
    custom_dirs: &[PathBuf],
    home: Option<&Path>,
) -> Result<Vec<ResolvedTarget>, ElenchusError> {
    let mut targets: Vec<ResolvedTarget> = Vec::new();

    if !harnesses.is_empty() {
        let home_dir = match home {
            Some(p) => p.to_path_buf(),
            None => resolve_home_dir()?,
        };
        for &harness in harnesses {
            let dir = harness.skill_dir(&home_dir);
            push_target(&mut targets, dir, harness.display_name().to_string());
        }
    }

    for root in custom_dirs {
        if root.as_os_str().is_empty() {
            return Err(ElenchusError::EmptyField { field: "dir" });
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadowWarning {
    pub harness: &'static str,
    pub path: PathBuf,
}

/// Detect existing harness-specific skill files that may shadow `~/.agents/skills/elenchus`.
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

pub fn install_to_dir(skill_dir: &Path) -> Result<PathBuf, ElenchusError> {
    fs::create_dir_all(skill_dir)?;
    let skill_file = skill_dir.join(SKILL_FILE_NAME);
    let tmp_file = skill_dir.join(format!(".{SKILL_FILE_NAME}.tmp.{}", std::process::id()));
    fs::write(&tmp_file, EMBEDDED_SKILL_MD)?;
    fs::rename(&tmp_file, &skill_file)?;
    Ok(skill_file)
}

/// Remove only `SKILL.md` and delete `skill_dir` if it becomes empty.
/// Returns `Ok(true)` if a file was removed, `Ok(false)` if nothing was installed there.
pub fn uninstall_from_dir(skill_dir: &Path) -> Result<bool, ElenchusError> {
    let skill_file = skill_dir.join(SKILL_FILE_NAME);
    if skill_file.symlink_metadata().is_err() {
        return Ok(false);
    }
    fs::remove_file(&skill_file)?;
    let _ = fs::remove_dir(skill_dir);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
