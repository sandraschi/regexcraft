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

const TRACER_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Tracer,
        sub: 0,
        en: "Execution Trace",
        de: "Ausfuehrungsablauf",
    },
    SubPage {
        page: Page::Tracer,
        sub: 1,
        en: "Match Spans",
        de: "Trefferbereiche",
    },
];

const GROUPS_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Groups,
        sub: 0,
        en: "Capture-Group Table",
        de: "Gruppentabelle",
    },
    SubPage {
        page: Page::Groups,
        sub: 1,
        en: "Saved Sessions",
        de: "Gespeicherte Sitzungen",
    },
];

const BACKTRACK_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Backtrack,
        sub: 0,
        en: "Risk Report",
        de: "Risikobericht",
    },
    SubPage {
        page: Page::Backtrack,
        sub: 1,
        en: "Evil-Input Probe",
        de: "Eingabe-Pruefung",
    },
];

const PIPELINE_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Pipeline,
        sub: 0,
        en: "Byte Pipeline",
        de: "Byte-Pipeline",
    },
    SubPage {
        page: Page::Pipeline,
        sub: 1,
        en: "Step Reference",
        de: "Schritt-Referenz",
    },
];

const TESTGEN_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::TestGen,
        sub: 0,
        en: "Generated Test Cases",
        de: "Erzeugte Testfaelle",
    },
    SubPage {
        page: Page::TestGen,
        sub: 1,
        en: "Seed & Count",
        de: "Startwert & Anzahl",
    },
];

const ASSISTANT_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Chat,
        sub: 0,
        en: "Chat",
        de: "Chat",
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
        en: "Help (F1)",
        de: "Hilfe (F1)",
    },
];

static WORKBENCHES: [CraftWorkbench; 6] = [
    CraftWorkbench {
        id: "tracer",
        en: "1. Pattern Tracer",
        de: "1. Muster-Ablauf",
        subpages: TRACER_SUBS,
    },
    CraftWorkbench {
        id: "groups",
        en: "2. Groups Table",
        de: "2. Gruppentabelle",
        subpages: GROUPS_SUBS,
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
