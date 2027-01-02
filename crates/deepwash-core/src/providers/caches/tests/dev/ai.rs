use super::{Folder, SYSTEMS, check_each, open_home};
use crate::model::Risk;
use crate::safety::System;

const MODELS_THAT_COME_BACK: [(&[System], &str); 5] = [
    (&SYSTEMS, ".cache/huggingface/hub"),
    (&SYSTEMS, ".cache/huggingface/xet"),
    (&SYSTEMS, ".cache/torch/hub/checkpoints"),
    (&[System::Linux], ".cache/llama.cpp"),
    (&[System::MacOs], "Library/Caches/llama.cpp"),
];
const STORES_WITH_MODELS_OF_A_PERSON: [(&[System], &str); 6] = [
    (&SYSTEMS, ".ollama/models"),
    (&SYSTEMS, ".lmstudio/models"),
    (&[System::Linux], ".local/share/Jan/data/llamacpp/models"),
    (
        &[System::MacOs],
        "Library/Application Support/Jan/data/llamacpp/models",
    ),
    (
        &[System::MacOs],
        "Library/Application Support/Jan/data/mlx/models",
    ),
    (
        &[System::Windows],
        "AppData/Roaming/Jan/data/llamacpp/models",
    ),
];
const ON_EVERY_SYSTEM: [Folder; 9] = [
    Folder {
        caches: &[".cache/huggingface/hub", ".cache/huggingface/xet"],
        stays: &[
            ".cache/huggingface/assets/tool/prepared/one",
            ".cache/huggingface/datasets/mine/0.0.0/one.arrow",
            ".cache/huggingface/stored_tokens",
            ".cache/huggingface/token",
        ],
    },
    Folder {
        caches: &[".cache/torch/hub/checkpoints"],
        stays: &[
            ".cache/torch/hub/person_model_main/hubconf.py",
            ".cache/torch/hub/trusted_list",
            ".cache/torch/kernels/one",
        ],
    },
    Folder {
        caches: &[".ollama/models"],
        stays: &[
            ".ollama/history",
            ".ollama/id_ed25519",
            ".ollama/logs/server.log",
            ".ollama/server.json",
        ],
    },
    Folder {
        caches: &[".lmstudio/models"],
        stays: &[
            ".lmstudio/bin/lms",
            ".lmstudio/config-presets/mine.preset.json",
            ".lmstudio/conversations/one.conversation.json",
            ".lmstudio/user-files/letter.pdf",
        ],
    },
    Folder {
        caches: &[".cache/opencode", ".local/share/opencode/log/one.log"],
        stays: &[
            ".config/opencode/opencode.json",
            ".local/share/opencode/auth.json",
            ".local/share/opencode/opencode.db",
            ".local/share/opencode/repos/one/HEAD",
            ".local/state/opencode/kv.json",
        ],
    },
    Folder {
        caches: &[".claude/debug/one.txt"],
        stays: &[
            ".claude/.credentials.json",
            ".claude/CLAUDE.md",
            ".claude/file-history/1a2b/letter@v1",
            ".claude/history.jsonl",
            ".claude/plans/one.md",
            ".claude/projects/work/1a2b.jsonl",
            ".claude/projects/work/memory/MEMORY.md",
            ".claude/settings.json",
            ".local/bin/claude",
            ".local/share/claude/versions/2.1.300/claude",
            ".local/share/claude/versions/2.1.301/claude",
            ".local/share/claude/versions/2.1.302/claude",
        ],
    },
    Folder {
        caches: &[".codex/log/codex-tui.log"],
        stays: &[
            ".codex/auth.json",
            ".codex/config.toml",
            ".codex/history.jsonl",
            ".codex/sessions/2027/01/01/one.jsonl",
            ".codex/state_5.sqlite",
        ],
    },
    Folder {
        caches: &[".copilot/logs/process-1700000000000-12.log"],
        stays: &[
            ".copilot/config.json",
            ".copilot/installed-plugins/one/plugin.json",
            ".copilot/mcp-config.json",
            ".copilot/session-state/1a2b/events.jsonl",
            ".copilot/session-store.db",
        ],
    },
    Folder {
        caches: &[],
        stays: &[
            ".cache/copilot/pkg/universal/1.0.0/index.js",
            ".gemini/tmp/1a2b/chats/one.json",
            "AppData/Local/copilot/pkg/universal/1.0.0/index.js",
            "AppData/Local/llama.cpp/llama-server.exe",
            "Library/Caches/copilot/pkg/universal/1.0.0/index.js",
        ],
    },
];
const JAN_ON_LINUX: [Folder; 1] = [Folder {
    caches: &[".local/share/Jan/data/llamacpp/models"],
    stays: &[
        ".local/share/Jan/data/assistants/jan/assistant.json",
        ".local/share/Jan/data/files/letter.pdf",
        ".local/share/Jan/data/llamacpp/backends/b1/linux/llama-server",
        ".local/share/Jan/data/threads/1a2b/messages.jsonl",
    ],
}];
const JAN_ON_MACOS: [Folder; 1] = [Folder {
    caches: &[
        "Library/Application Support/Jan/data/llamacpp/models",
        "Library/Application Support/Jan/data/mlx/models",
    ],
    stays: &["Library/Application Support/Jan/data/threads/1a2b/messages.jsonl"],
}];
const JAN_ON_WINDOWS: [Folder; 1] = [Folder {
    caches: &["AppData/Roaming/Jan/data/llamacpp/models"],
    stays: &["AppData/Roaming/Jan/data/threads/1a2b/messages.jsonl"],
}];

fn check_risk(places: &[(&[System], &str)], expected: Risk) {
    for (systems, place) in places {
        for system in *systems {
            let home = open_home(*system);
            home.write(&format!("{place}/model.gguf"));
            let item = home.find_only();
            assert_eq!(item.risk, expected, "{system:?} {place}");
            assert!(!item.preselected, "{system:?} {place}");
        }
    }
}

#[test]
fn ai_models_are_costly() {
    check_risk(&MODELS_THAT_COME_BACK, Risk::Costly);
}

#[test]
fn a_model_made_by_the_person_is_data() {
    check_risk(&STORES_WITH_MODELS_OF_A_PERSON, Risk::Data);
}

#[test]
fn tokens_conversations_and_versions_of_ai_tools_stay() {
    check_each(&SYSTEMS, &ON_EVERY_SYSTEM);
    check_each(&[System::Linux], &JAN_ON_LINUX);
    check_each(&[System::MacOs], &JAN_ON_MACOS);
    check_each(&[System::Windows], &JAN_ON_WINDOWS);
}
