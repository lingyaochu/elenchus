//! Which prompt sections a directive includes.
//!
//! Prompts are plain Markdown. A `## ` section listed in `CONDITIONAL_SECTIONS` appears only
//! when its condition holds; every other section always appears. The CLI already knows these
//! conditions, so the model receives only the rules that apply and never picks a branch itself.

use crate::prompt_loader::{PromptKey, PromptLoader};
use crate::session::Session;
use crate::tracks::theory::{CognitiveLevel, Phase, PremiseKind};

/// What the CLI prints around the finished directive when a session closes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Closing {
    pub sealed_listed: bool,
    pub due_listed: bool,
    pub parent_resumes: bool,
}

/// The state a directive is rendered for: a live turn, or a session that is closing.
#[derive(Debug, Clone, Copy)]
pub struct DirectiveContext<'a> {
    pub session: &'a Session,
    pub closing: Option<Closing>,
}

impl DirectiveContext<'_> {
    fn level(&self) -> CognitiveLevel {
        self.session.theory().cognitive_level
    }

    fn slot(&self) -> Option<PremiseKind> {
        self.session.theory().verify.current_slot().map(|s| s.kind)
    }

    fn fail_count(&self) -> u8 {
        match &self.session.theory().phase {
            Phase::Dissonance(ctx) => ctx.fail_count,
            Phase::Probe | Phase::Guide | Phase::Verify | Phase::Consolidate | Phase::Finished => 0,
        }
    }

    fn closing(&self) -> Closing {
        self.closing.unwrap_or_default()
    }
}

pub struct ConditionalSection {
    pub prompt: PromptKey,
    pub heading: &'static str,
    pub applies: fn(&DirectiveContext<'_>) -> bool,
}

/// Every section whose presence depends on state. Mutually exclusive sections sit next to each
/// other so their conditions can be read as one branch.
pub const CONDITIONAL_SECTIONS: &[ConditionalSection] = &[
    section(PromptKey::TheoryStateA, "Unpacked Module", |c| {
        c.session.parent_context.is_some()
    }),
    section(PromptKey::TheoryStateB, "Faded Worked Example Entry", |c| {
        c.level() == CognitiveLevel::Low
    }),
    section(PromptKey::TheoryStateB, "Pure Active Generation", |c| {
        c.level() != CognitiveLevel::Low
    }),
    section(PromptKey::TheoryStateC, "Sound Scenario", |c| {
        c.slot() == Some(PremiseKind::Sound)
    }),
    section(PromptKey::TheoryStateC, "Flawed Scenario", |c| {
        c.slot() == Some(PremiseKind::Flawed)
    }),
    section(
        PromptKey::TheoryStateC,
        "Covert Misconception Re-Test",
        |c| !c.session.theory().misconceptions.is_empty(),
    ),
    section(PromptKey::TheoryStateC, "Cold Review", |c| {
        c.session.is_review()
    }),
    section(PromptKey::TheoryStateD, "Paradox", |c| c.fail_count() == 0),
    section(PromptKey::TheoryStateD, "Concrete Downgrade", |c| {
        c.fail_count() == 1
    }),
    section(PromptKey::TheoryStateD, "Atomic Decompose", |c| {
        c.fail_count() >= 2
    }),
    section(PromptKey::TheoryStateD, "Deadlock Check", |c| {
        c.fail_count() >= 3 && !c.session.is_review()
    }),
    section(PromptKey::TheoryStateD, "Cold Review Deadlock", |c| {
        c.fail_count() >= 3 && c.session.is_review()
    }),
    section(PromptKey::TheoryFinished, "Learning Summary", |c| {
        !c.session.is_review()
    }),
    section(PromptKey::TheoryFinished, "Sealed Modules", |c| {
        c.closing().sealed_listed
    }),
    section(PromptKey::TheoryFinished, "Due Review", |c| {
        c.closing().due_listed
    }),
    section(PromptKey::TheoryFinished, "Review Summary", |c| {
        c.session.is_review()
    }),
    section(PromptKey::TheoryFinished, "Resume Parent", |c| {
        c.closing().parent_resumes
    }),
    section(PromptKey::TheoryFinished, "Exit", |c| {
        !c.closing().parent_resumes
    }),
    // The commands these rules name must be ones the session accepts right now.
    section(PromptKey::CommonRedlines, "Encapsulation Commands", |c| {
        c.session.allowed_commands().contains(&"seal")
    }),
    section(PromptKey::CommonRedlines, "Session Control", |c| {
        c.session.allowed_commands().contains(&"pause")
    }),
];

const fn section(
    prompt: PromptKey,
    heading: &'static str,
    applies: fn(&DirectiveContext<'_>) -> bool,
) -> ConditionalSection {
    ConditionalSection {
        prompt,
        heading,
        applies,
    }
}

/// Renders the directive for `key`, keeping a section unless a matching conditional section
/// rejects it. Active turns always include `CommonPrinciples` and `CommonRedlines`; closing
/// directives include only `CommonRedlines`.
pub fn render(prompts: &PromptLoader, key: PromptKey, ctx: DirectiveContext<'_>) -> String {
    let keys: &[PromptKey] = if ctx.closing.is_some() {
        &[key, PromptKey::CommonRedlines]
    } else {
        &[key, PromptKey::CommonPrinciples, PromptKey::CommonRedlines]
    };
    let mut out = prompts.render(keys, |prompt, heading| {
        CONDITIONAL_SECTIONS
            .iter()
            .filter(|s| s.prompt == prompt && s.heading == heading)
            .all(|s| (s.applies)(&ctx))
    });
    if ctx.closing.is_none()
        && let Some(target) = &ctx.session.review_of
    {
        out.push_str("\n\n---\n\n# Cold Review Reference Schema (Tutor-Only — NEVER reveal)\n");
        out.push_str(&target.summary);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_conditional_section_exists_in_its_prompt() {
        for s in CONDITIONAL_SECTIONS {
            let heading = format!("## {}", s.heading);
            assert!(
                s.prompt.embedded().lines().any(|l| l.trim() == heading),
                "{:?} has no `{heading}` section",
                s.prompt
            );
        }
    }
}
