pub const PLACES_OF_AI: &[(&str, &str)] = &[
    (
        "~/.ollama/models",
        "the models of Ollama, those of the person among them, so the rule is data. The key of the account is beside it",
    ),
    (
        "~/.lmstudio/models",
        "the models of LM Studio, imported ones among them, so the rule is data. The conversations are beside it",
    ),
    (
        "~/.local/share/Jan/data/llamacpp/models",
        "the models of Jan, imported ones among them, so the rule is data. The conversations are in 'threads', elsewhere in 'data'",
    ),
    (
        "~/Library/Application Support/Jan/data/llamacpp/models",
        "the models of Jan, imported ones among them, so the rule is data. The conversations are in 'threads', elsewhere in 'data'",
    ),
    (
        "~/Library/Application Support/Jan/data/mlx/models",
        "the models of Jan, imported ones among them, so the rule is data. The conversations are in 'threads', elsewhere in 'data'",
    ),
    (
        "%APPDATA%/Jan/data/llamacpp/models",
        "the models of Jan, imported ones among them, so the rule is data. The conversations are in 'threads', elsewhere in 'data'",
    ),
    (
        "~/.local/share/opencode/log/*",
        "the logs of OpenCode. The sessions and the login are beside 'log'",
    ),
    (
        "~/.claude/debug/*",
        "the debug logs of Claude Code, one for each session. The conversations are in 'projects', beside 'debug'",
    ),
    (
        "~/.codex/log/*",
        "the logs of Codex. The login, the history and the sessions are beside 'log'",
    ),
    (
        "~/.copilot/logs/*",
        "the logs of GitHub Copilot CLI, which its page calls safe to delete. The sessions are beside 'logs'",
    ),
];
