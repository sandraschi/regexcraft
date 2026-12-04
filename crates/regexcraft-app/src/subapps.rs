//! Hierarchical `SubApp` sidebar registry for RegexCraft's 6 workbenches.

use crate::app::{AppLocale, Page};

#[derive(Debug, Clone, Copy)]
pub struct SubPage {
    pub page: Page,
    pub sub: usize,
    pub en: &'static str,
    pub de: &'static str,
}

impl SubPage {
    pub fn label(&self, locale: AppLocale) -> &'static str {
        match locale {
            AppLocale::En => self.en,
            AppLocale::De => self.de,
        }
    }
}

pub trait SubApp: Sync {
    fn id(&self) -> &'static str;
    fn title(&self, locale: AppLocale) -> &'static str;
    fn subpages(&self) -> &'static [SubPage];
}

struct CraftWorkbench {
    id: &'static str,
    en: &'static str,
    de: &'static str,
    subpages: &'static [SubPage],
}

impl SubApp for CraftWorkbench {
    fn id(&self) -> &'static str {
        self.id
    }

    fn title(&self, locale: AppLocale) -> &'static str {
        match locale {
            AppLocale::En => self.en,
            AppLocale::De => self.de,
        }
    }

    fn subpages(&self) -> &'static [SubPage] {
        self.subpages
    }
}

const STUDIO_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Tracer,
        sub: 0,
        en: "Explain & Highlight",
        de: "Erklaeren & Markieren",
    },
    SubPage {
        page: Page::Tracer,
        sub: 1,
        en: "All Matches & Groups",
        de: "Alle Treffer & Gruppen",
    },
    SubPage {
        page: Page::Tracer,
        sub: 2,
        en: "Step Trace",
        de: "Schritt-Ablauf",
    },
];

const REPLACE_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Groups,
        sub: 0,
        en: "Find & Replace",
        de: "Suchen & Ersetzen",
    },
    SubPage {
        page: Page::Groups,
        sub: 1,
        en: "Code Export & Saves",
        de: "Code-Export & Sitzungen",
    },
];

const BACKTRACK_SUBS: &[SubPage] = &[SubPage {
    page: Page::Backtrack,
    sub: 0,
    en: "ReDoS Risk & Probe",
    de: "ReDoS-Risiko & Pruefung",
}];

const PIPELINE_SUBS: &[SubPage] = &[SubPage {
    page: Page::Pipeline,
    sub: 0,
    en: "Transform Chain",
    de: "Transformationskette",
}];

const TESTGEN_SUBS: &[SubPage] = &[SubPage {
    page: Page::TestGen,
    sub: 0,
    en: "Match & Near-Miss",
    de: "Treffer & Gegenbeispiele",
}];

const ASSISTANT_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Chat,
        sub: 0,
        en: "Assistant Chat",
        de: "Assistent-Chat",
    },
    SubPage {
        page: Page::LlmSettings,
        sub: 0,
        en: "LLM Setup",
        de: "LLM-Einstellungen",
    },
    SubPage {
        page: Page::Help,
        sub: 0,
        en: "User Guide (F1)",
        de: "Handbuch (F1)",
    },
];

static WORKBENCHES: [CraftWorkbench; 6] = [
    CraftWorkbench {
        id: "studio",
        en: "1. Live Studio",
        de: "1. Live-Studio",
        subpages: STUDIO_SUBS,
    },
    CraftWorkbench {
        id: "replace",
        en: "2. Replace & Export",
        de: "2. Ersetzen & Export",
        subpages: REPLACE_SUBS,
    },
    CraftWorkbench {
        id: "backtrack",
        en: "3. Backtrack Lab",
        de: "3. Backtrack-Labor",
        subpages: BACKTRACK_SUBS,
    },
    CraftWorkbench {
        id: "pipeline",
        en: "4. Byte Pipeline",
        de: "4. Byte-Pipeline",
        subpages: PIPELINE_SUBS,
    },
    CraftWorkbench {
        id: "testgen",
        en: "5. Test Generator",
        de: "5. Test-Generator",
        subpages: TESTGEN_SUBS,
    },
    CraftWorkbench {
        id: "assistant",
        en: "6. Assistant & Help",
        de: "6. Assistent & Hilfe",
        subpages: ASSISTANT_SUBS,
    },
];

pub fn registry() -> Vec<&'static dyn SubApp> {
    WORKBENCHES.iter().map(|w| w as &dyn SubApp).collect()
}
