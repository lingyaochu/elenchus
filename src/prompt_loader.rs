use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKey {
    CommonPrinciples,
    CommonRedlines,
    TheoryStateA,
    TheoryStateB,
    TheoryStateC,
    TheoryStateD,
    TheoryStateE,
    TheoryFinished,
}

impl PromptKey {
    pub const ALL: [Self; 8] = [
        Self::CommonPrinciples,
        Self::CommonRedlines,
        Self::TheoryStateA,
        Self::TheoryStateB,
        Self::TheoryStateC,
        Self::TheoryStateD,
        Self::TheoryStateE,
        Self::TheoryFinished,
    ];

    pub fn relative_path(self) -> &'static str {
        match self {
            Self::CommonPrinciples => "common/principles.md",
            Self::CommonRedlines => "common/redlines.md",
            Self::TheoryStateA => "theory/state_a_probe.md",
            Self::TheoryStateB => "theory/state_b_guide.md",
            Self::TheoryStateC => "theory/state_c_verify.md",
            Self::TheoryStateD => "theory/state_d_dissonance.md",
            Self::TheoryStateE => "theory/state_e_consolidate.md",
            Self::TheoryFinished => "theory/finished.md",
        }
    }

    pub(crate) fn embedded(self) -> &'static str {
        match self {
            Self::CommonPrinciples => include_str!("../prompts/common/principles.md"),
            Self::CommonRedlines => include_str!("../prompts/common/redlines.md"),
            Self::TheoryStateA => include_str!("../prompts/theory/state_a_probe.md"),
            Self::TheoryStateB => include_str!("../prompts/theory/state_b_guide.md"),
            Self::TheoryStateC => include_str!("../prompts/theory/state_c_verify.md"),
            Self::TheoryStateD => include_str!("../prompts/theory/state_d_dissonance.md"),
            Self::TheoryStateE => include_str!("../prompts/theory/state_e_consolidate.md"),
            Self::TheoryFinished => include_str!("../prompts/theory/finished.md"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PromptLoader {
    override_dir: Option<PathBuf>,
}

impl PromptLoader {
    pub fn new(override_dir: Option<PathBuf>) -> Self {
        let dir = override_dir.or_else(|| {
            std::env::var_os("ELENCHUS_PROMPTS_DIR")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        });
        Self { override_dir: dir }
    }

    pub fn load(&self, key: PromptKey) -> String {
        if let Some(dir) = &self.override_dir {
            let candidate = dir.join(key.relative_path());
            if let Ok(content) = std::fs::read_to_string(&candidate) {
                return content;
            }
        }
        key.embedded().to_string()
    }

    /// Renders the directive for `key`: the phase body, optional principles, and red lines.
    /// Each `## ` section is kept only if `keep(prompt, heading)` holds.
    pub fn render(
        &self,
        key: PromptKey,
        include_principles: bool,
        keep: impl Fn(PromptKey, &str) -> bool,
    ) -> String {
        let mut keys = vec![key];
        if include_principles {
            keys.push(PromptKey::CommonPrinciples);
        }
        keys.push(PromptKey::CommonRedlines);
        keys.into_iter()
            .map(|k| keep_sections(&self.load(k), |heading| keep(k, heading)))
            .collect::<Vec<_>>()
            .join("\n\n---\n\n")
    }
}

/// Keeps the text before the first `## ` heading, plus each `## ` section whose heading passes
/// `keep`. A section runs until the next `## ` heading.
pub fn keep_sections(markdown: &str, keep: impl Fn(&str) -> bool) -> String {
    let mut kept = true;
    let mut out = String::with_capacity(markdown.len());
    for line in markdown.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            kept = keep(heading.trim());
        }
        if kept {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_sections_drops_only_rejected_sections() {
        let markdown =
            "# Title\nintro\n\n## Keep\nkept\n\n## Drop\ndropped\n- list\n\n## Tail\ntail\n";
        assert_eq!(
            keep_sections(markdown, |heading| heading != "Drop"),
            "# Title\nintro\n\n## Keep\nkept\n\n## Tail\ntail"
        );
    }

    #[test]
    fn embedded_prompts_are_non_empty() {
        let loader = PromptLoader::new(None);
        for key in PromptKey::ALL {
            assert!(!loader.load(key).trim().is_empty(), "{key:?} was empty");
        }
    }
}
