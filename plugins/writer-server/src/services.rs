//! Services on the internet that write with a key. Addresses, models and limits change
//! often: this table is the only place that knows them (read on 2026-12-25).
use studio_domain::ports::Choice;

/// How a service wants to be asked.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Speech {
    /// "chat completions": nearly everybody.
    Chat,
    /// "messages": Anthropic.
    Messages,
}

pub struct Service {
    /// As in studio.toml.
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub cost: &'static str,
    pub url: &'static str,
    pub speech: Speech,
    /// Where the user gets a key.
    pub keys: &'static str,
    /// The variable that may hold the key instead of the page.
    pub variable: &'static str,
    /// Models that fit this work, the best choice first: (id, name, what to know).
    pub models: &'static [(&'static str, &'static str, &'static str)],
    /// When the limit of a day ends.
    pub new_day: &'static str,
    /// Every model has a limit of its own. When one has no time or nothing left for today, the
    /// next one of this line answers. Empty = no model may take the place of another one.
    pub line: &'static [&'static str],
    /// The one of them that writes best but may be asked only a few times a day. With "auto" it
    /// writes the words that people hear, and the others do the small questions. "" = nobody.
    pub best: &'static str,
}

/// The model that means: the first one of the line that has time.
pub const AUTO: &str = "auto";

pub const SERVICES: [Service; 4] = [
    Service {
        id: "gemini",
        name: "Gemini",
        about: "Google's models with a free key, no credit card. The idea, the articles and the story are sent to Google. With a free key Google may use them to improve its products and people there may read them, so write nothing private.",
        cost: "free with a key, limited per day",
        url: "https://generativelanguage.googleapis.com/v1beta/openai",
        speech: Speech::Chat,
        keys: "https://aistudio.google.com/apikey",
        variable: "GEMINI_API_KEY",
        // measured on 2026-12-26 with a free key, 200 words: Flash-Lite 2 s, 3.6 Flash 15 s,
        // Helium 30 to 41 s, Hydrogen 62 s; 3.8 Flash did not answer within two minutes
        models: &[
            (AUTO, "Automatic", "3.6 Flash writes the story, the quick ones check it; when one is used up for today, the next one goes on"),
            ("gemini-3.5-flash-lite", "Gemini 3.5 Flash-Lite", "very quick; 500 questions a day are free"),
            ("gemini-3.1-flash-lite", "Gemini 3.1 Flash-Lite", "very quick; 500 questions a day are free"),
            ("gemini-3.6-flash", "Gemini 3.6 Flash", "slower; 20 questions a day are free"),
            ("gemini-helium", "Gemini Helium", "slow with a free key; 20 questions a day are free"),
            ("gemini-4-hydrogen", "Gemini Hydrogen", "very slow with a free key; 20 questions a day are free"),
        ],
        new_day: "It starts again at midnight in California.",
        line: &["gemini-3.5-flash-lite", "gemini-3.1-flash-lite", "gemini-3.6-flash", "gemini-helium", "gemini-4-hydrogen"],
        best: "gemini-3.6-flash",
    },
    Service {
        id: "groq",
        name: "Groq",
        about: "Open models on very fast computers, with a free key. The idea, the articles and the story are sent to Groq. The free plan allows little per minute, so the studio waits now and then; it is enough for about 5 videos a day.",
        cost: "free with a key, limited per day",
        url: "https://api.groq.com/openai/v1",
        speech: Speech::Chat,
        keys: "https://console.groq.com/keys",
        variable: "GROQ_API_KEY",
        models: &[("openai/gpt-oss-120b", "GPT-OSS 120B", "the biggest one here"), ("qwen/qwen3.8-27b", "Qwen 3.8 27B", "smaller"), ("openai/gpt-oss-20b", "GPT-OSS 20B", "the smallest, weaker stories")],
        new_day: "It frees up little by little during the day.",
        line: &["openai/gpt-oss-120b", "qwen/qwen3.8-27b", "openai/gpt-oss-20b"],
        best: "",
    },
    Service {
        id: "openrouter",
        name: "OpenRouter",
        about: "One key for the models of many companies; the studio only offers those that cost nothing. What you write goes to OpenRouter and from there to the company of the model, and some of them learn from it. 50 questions a day are free, enough for about 6 videos.",
        cost: "free models only, 50 questions a day",
        url: "https://openrouter.ai/api/v1",
        speech: Speech::Chat,
        keys: "https://openrouter.ai/settings/keys",
        variable: "OPENROUTER_API_KEY",
        models: &[("google/gemma-4-31b-it:free", "Gemma 4 31B", "the big sister of the model on this computer"), ("z-ai/glm-5.3:free", "GLM 5.3", ""), ("nvidia/nemotron-3-ultra-550b-a55b:free", "Nemotron 3 Ultra", "")],
        new_day: "It starts again at midnight UTC.",
        // the 50 questions a day are for all models together
        line: &[],
        best: "",
    },
    Service {
        id: "anthropic",
        name: "Claude with a key",
        about: "For a computer without Claude Code, such as a server. Every word is paid for. The idea, the articles and the story are sent to Anthropic.",
        cost: "paid for every word",
        url: "https://api.anthropic.com/v1",
        speech: Speech::Messages,
        keys: "https://platform.claude.com/settings/keys",
        variable: "ANTHROPIC_API_KEY",
        models: &[("claude-sonnet-5-6", "Sonnet 5.6", "$2 for a million tokens read, $10 written"), ("claude-haiku-5-5", "Haiku 5.5", "from $0.10 read, $0.50 written; weaker stories"), ("claude-opus-5-6", "Opus 5.6", "$4 read, $20 written")],
        new_day: "",
        line: &[],
        best: "",
    },
];

pub fn service(id: &str) -> Option<&'static Service> {
    SERVICES.iter().find(|s| s.id == id)
}

impl Service {
    /// What the user may choose from. "offered": what the service says it has now; empty
    /// when it was not asked. A model that is gone is not shown.
    pub fn choices(&self, offered: &[Choice]) -> Vec<Choice> {
        let bare = |id: &str| id.trim_start_matches("models/").to_string();
        let mut out: Vec<Choice> = self
            .models
            .iter()
            .filter(|m| offered.is_empty() || m.0 == AUTO || offered.iter().any(|o| bare(&o.id) == m.0))
            .map(|m| Choice { id: m.0.into(), title: m.1.into(), about: m.2.into(), ..Default::default() })
            .collect();
        // new free models appear every month; only here can we see that they are free
        if self.id == "openrouter" {
            let more = offered.iter().filter(|o| o.id.ends_with(":free") && !self.models.iter().any(|m| m.0 == o.id));
            out.extend(more.map(|o| Choice { about: "not tried by us".into(), ..o.clone() }));
        }
        out
    }
}

/// How little a model can think: a story needs no long thoughts, and they cost time and limit.
pub fn effort(model: &str) -> Option<&'static str> {
    match model {
        "gemini-helium" => Some("minimal"),
        // the other Gemini models refuse "minimal"
        m if m.starts_with("gemini-") => Some("low"),
        m if m.contains("gpt-oss") => Some("low"),
        _ => None,
    }
}
