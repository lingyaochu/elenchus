use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKey {
    CommonPrinciples,
    CommonRedlines,
    TheoryStateA,
    TheoryStateBLow,
    TheoryStateB,
    TheoryStateC,
    TheoryReviewVerify,
    TheoryStateD0,
    TheoryStateD1,
    TheoryStateD2,
    TheoryStateE,
    TheoryFinished,
    TheoryReviewFinished,
}

impl PromptKey {
    pub fn relative_path(self) -> &'static str {
        match self {
            Self::CommonPrinciples => "common/principles.md",
            Self::CommonRedlines => "common/redlines.md",
            Self::TheoryStateA => "theory/state_a_probe.md",
            Self::TheoryStateBLow => "theory/state_b_guide_low.md",
            Self::TheoryStateB => "theory/state_b_guide.md",
            Self::TheoryStateC => "theory/state_c_verify.md",
            Self::TheoryReviewVerify => "theory/review_verify.md",
            Self::TheoryStateD0 => "theory/state_d_level0.md",
            Self::TheoryStateD1 => "theory/state_d_level1.md",
            Self::TheoryStateD2 => "theory/state_d_level2.md",
            Self::TheoryStateE => "theory/state_e_consolidate.md",
            Self::TheoryFinished => "theory/finished.md",
            Self::TheoryReviewFinished => "theory/review_finished.md",
        }
    }

    fn embedded(self) -> &'static str {
        match self {
            Self::CommonPrinciples => include_str!("../prompts/common/principles.md"),
            Self::CommonRedlines => include_str!("../prompts/common/redlines.md"),
            Self::TheoryStateA => include_str!("../prompts/theory/state_a_probe.md"),
            Self::TheoryStateBLow => include_str!("../prompts/theory/state_b_guide_low.md"),
            Self::TheoryStateB => include_str!("../prompts/theory/state_b_guide.md"),
            Self::TheoryStateC => include_str!("../prompts/theory/state_c_verify.md"),
            Self::TheoryReviewVerify => include_str!("../prompts/theory/review_verify.md"),
            Self::TheoryStateD0 => include_str!("../prompts/theory/state_d_level0.md"),
            Self::TheoryStateD1 => include_str!("../prompts/theory/state_d_level1.md"),
            Self::TheoryStateD2 => include_str!("../prompts/theory/state_d_level2.md"),
            Self::TheoryStateE => include_str!("../prompts/theory/state_e_consolidate.md"),
            Self::TheoryFinished => include_str!("../prompts/theory/finished.md"),
            Self::TheoryReviewFinished => include_str!("../prompts/theory/review_finished.md"),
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

    pub fn render_directive(&self, active_key: PromptKey, include_principles: bool) -> String {
        let mut parts = Vec::new();
        parts.push(self.load(active_key).trim().to_string());
        if include_principles {
            parts.push(self.load(PromptKey::CommonPrinciples).trim().to_string());
        }
        parts.push(self.load(PromptKey::CommonRedlines).trim().to_string());
        parts.join("\n\n---\n\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_prompts_are_non_empty() {
        let loader = PromptLoader::new(None);
        let keys = [
            PromptKey::CommonPrinciples,
            PromptKey::CommonRedlines,
            PromptKey::TheoryStateA,
            PromptKey::TheoryStateBLow,
            PromptKey::TheoryStateB,
            PromptKey::TheoryStateC,
            PromptKey::TheoryReviewVerify,
            PromptKey::TheoryStateD0,
            PromptKey::TheoryStateD1,
            PromptKey::TheoryStateD2,
            PromptKey::TheoryStateE,
            PromptKey::TheoryFinished,
            PromptKey::TheoryReviewFinished,
        ];
        for key in keys {
            assert!(!loader.load(key).trim().is_empty(), "{key:?} was empty");
        }
    }
}
