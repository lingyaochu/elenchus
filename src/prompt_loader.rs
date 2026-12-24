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

    fn embedded(self) -> &'static str {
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

    pub fn wrap_directive(&self, active_body: &str, include_principles: bool) -> String {
        let mut parts = Vec::new();
        parts.push(active_body.trim().to_string());
        if include_principles {
            parts.push(self.load(PromptKey::CommonPrinciples).trim().to_string());
        }
        parts.push(self.load(PromptKey::CommonRedlines).trim().to_string());
        parts.join("\n\n---\n\n")
    }

    pub fn render_directive(&self, active_key: PromptKey, include_principles: bool) -> String {
        let body = self.load(active_key);
        self.wrap_directive(&body, include_principles)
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
            PromptKey::TheoryStateB,
            PromptKey::TheoryStateC,
            PromptKey::TheoryStateD,
            PromptKey::TheoryStateE,
            PromptKey::TheoryFinished,
        ];
        for key in keys {
            assert!(!loader.load(key).trim().is_empty(), "{key:?} was empty");
        }
    }
}
