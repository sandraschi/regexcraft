//! Hierarchical `SubApp` sidebar registry for RegexCraft's 6 workbenches.
//!
//! All titles and labels resolve through `craft-i18n` stable `@id` keys
//! (supporting English, German with real umlauts, French, and Spanish).

use crate::app::Page;
use regexcraft_core::{tid, Lang};

#[derive(Debug, Clone, Copy)]
pub struct SubPage {
    pub page: Page,
    pub sub: usize,
    pub id: &'static str,
    pub fallback: &'static str,
}

impl SubPage {
    pub fn label(&self, locale: Lang) -> &'static str {
        tid(locale, self.id, self.fallback)
    }
}

pub trait SubApp: Sync {
    fn id(&self) -> &'static str;
    fn title(&self, locale: Lang) -> &'static str;
    fn subpages(&self) -> &'static [SubPage];
}

struct CraftWorkbench {
    id: &'static str,
    title_id: &'static str,
    fallback: &'static str,
    subpages: &'static [SubPage],
}

impl SubApp for CraftWorkbench {
    fn id(&self) -> &'static str {
        self.id
    }

    fn title(&self, locale: Lang) -> &'static str {
        tid(locale, self.title_id, self.fallback)
    }

    fn subpages(&self) -> &'static [SubPage] {
        self.subpages
    }
}

const STUDIO_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Tracer,
        sub: 0,
        id: "sidebar.studio.explain",
        fallback: "Explain & Highlight",
    },
    SubPage {
        page: Page::Tracer,
        sub: 1,
        id: "sidebar.studio.matches",
        fallback: "All Matches & Groups",
    },
    SubPage {
        page: Page::Tracer,
        sub: 2,
        id: "sidebar.studio.trace",
        fallback: "Step Trace",
    },
];

const REPLACE_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Groups,
        sub: 0,
        id: "sidebar.replace.find_replace",
        fallback: "Find & Replace",
    },
    SubPage {
        page: Page::Groups,
        sub: 1,
        id: "sidebar.replace.export_saves",
        fallback: "Code Export & Saves",
    },
];

const BACKTRACK_SUBS: &[SubPage] = &[SubPage {
    page: Page::Backtrack,
    sub: 0,
    id: "sidebar.backtrack.probe",
    fallback: "ReDoS Risk & Probe",
}];

const PIPELINE_SUBS: &[SubPage] = &[SubPage {
    page: Page::Pipeline,
    sub: 0,
    id: "sidebar.pipeline.chain",
    fallback: "Transform Chain",
}];

const TESTGEN_SUBS: &[SubPage] = &[SubPage {
    page: Page::TestGen,
    sub: 0,
    id: "sidebar.testgen.cases",
    fallback: "Match & Near-Miss",
}];

const ASSISTANT_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Chat,
        sub: 0,
        id: "sidebar.assistant.chat",
        fallback: "Assistant Chat",
    },
    SubPage {
        page: Page::LlmSettings,
        sub: 0,
        id: "sidebar.assistant.llm_setup",
        fallback: "LLM Setup",
    },
    SubPage {
        page: Page::Help,
        sub: 0,
        id: "sidebar.assistant.help",
        fallback: "User Guide (F1)",
    },
];

static WORKBENCHES: [CraftWorkbench; 6] = [
    CraftWorkbench {
        id: "studio",
        title_id: "sidebar.studio",
        fallback: "1. Live Studio",
        subpages: STUDIO_SUBS,
    },
    CraftWorkbench {
        id: "replace",
        title_id: "sidebar.replace",
        fallback: "2. Replace & Export",
        subpages: REPLACE_SUBS,
    },
    CraftWorkbench {
        id: "backtrack",
        title_id: "sidebar.backtrack",
        fallback: "3. Backtrack Lab",
        subpages: BACKTRACK_SUBS,
    },
    CraftWorkbench {
        id: "pipeline",
        title_id: "sidebar.pipeline",
        fallback: "4. Byte Pipeline",
        subpages: PIPELINE_SUBS,
    },
    CraftWorkbench {
        id: "testgen",
        title_id: "sidebar.testgen",
        fallback: "5. Test Generator",
        subpages: TESTGEN_SUBS,
    },
    CraftWorkbench {
        id: "assistant",
        title_id: "sidebar.assistant",
        fallback: "6. Assistant & Help",
        subpages: ASSISTANT_SUBS,
    },
];

pub fn registry() -> Vec<&'static dyn SubApp> {
    WORKBENCHES.iter().map(|w| w as &dyn SubApp).collect()
}
