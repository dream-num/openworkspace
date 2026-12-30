//! The list of programs this client knows, with how each is found, started and signed in to. Nothing of it is a setting:
//! a program is found by itself on the computer, and everything else is the person's own setup of it.
//!
//! One more program that speaks the Agent Client Protocol is one more entry here and in
//! `modules/copilot/contracts/devices.ts`. Its start is the one of the protocol's public registry.

use crate::find;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Codex,
    Claude,
    Antigravity,
    Gemini,
    Copilot,
    Cursor,
    OpenCode,
    Qwen,
    Kimi,
    CodeBuddy,
    Grok,
    Goose,
    Droid,
    Kiro,
    Kilo,
    DeepSeek,
}

/// What this client knows of a program before it looks for it.
pub(crate) struct About {
    /// The workspace's name for it, in `modules/copilot/contracts/devices.ts`.
    id: &'static str,
    name: &'static str,
    /// What it is called as a file.
    command: &'static str,
    /// What the person types in a terminal to sign in, with the program's own way.
    sign_in: &'static str,
    /// The first version that speaks as this client expects.
    since: &'static [u64],
    /// What it is started with to speak the Agent Client Protocol, and what is set for it. The two that speak
    /// something else have nothing here.
    pub acp: &'static [&'static str],
    pub set: &'static [(&'static str, &'static str)],
}

impl Kind {
    pub const ALL: [Self; 16] = [
        Self::Codex,
        Self::Claude,
        Self::Antigravity,
        Self::Gemini,
        Self::Copilot,
        Self::Cursor,
        Self::OpenCode,
        Self::Qwen,
        Self::Kimi,
        Self::CodeBuddy,
        Self::Grok,
        Self::Goose,
        Self::Droid,
        Self::Kiro,
        Self::Kilo,
        Self::DeepSeek,
    ];

    pub(crate) const fn about(self) -> About {
        const fn speaks(
            id: &'static str,
            name: &'static str,
            command: &'static str,
            sign_in: &'static str,
            since: &'static [u64],
            acp: &'static [&'static str],
        ) -> About {
            About {
                id,
                name,
                command,
                sign_in,
                since,
                acp,
                set: &[],
            }
        }
        match self {
            Self::Codex => speaks("codex", "Codex", "codex", "codex login", &[0, 172], &[]),
            Self::Claude => speaks(
                "claude",
                "Claude Code",
                "claude",
                "claude auth login",
                // The first that says whether somebody is signed in.
                &[2, 1, 41],
                &[],
            ),
            Self::Antigravity => speaks(
                "antigravity",
                "Antigravity",
                "agy",
                "agy login",
                &[1, 6],
                &["acp"],
            ),
            Self::Gemini => About {
                // Signed out, it would open a browser and wait for it. In a folder that it does not know it leaves out
                // the tools of the workspace without a word: its person chose this one for it.
                set: &[
                    ("NO_BROWSER", "true"),
                    ("GEMINI_CLI_TRUST_WORKSPACE", "true"),
                ],
                ..speaks(
                    "gemini",
                    "Gemini CLI",
                    "gemini",
                    "gemini",
                    &[0, 68],
                    &["--acp"],
                )
            },
            Self::Copilot => speaks(
                "copilot",
                "GitHub Copilot",
                "copilot",
                "copilot login",
                &[1, 0, 88],
                &["--acp"],
            ),
            Self::Cursor => speaks(
                "cursor",
                "Cursor",
                "cursor-agent",
                "cursor-agent login",
                &[2026],
                &["acp"],
            ),
            Self::OpenCode => About {
                // A question with choices has no place in the protocol: it asks in words.
                set: &[
                    ("OPENCODE_CLIENT", "acp"),
                    ("OPENCODE_ENABLE_QUESTION_TOOL", "false"),
                ],
                ..speaks(
                    "opencode",
                    "OpenCode",
                    "opencode",
                    "opencode auth login",
                    &[1],
                    &["acp"],
                )
            },
            Self::Qwen => speaks("qwen", "Qwen Code", "qwen", "qwen", &[0, 16], &["--acp"]),
            Self::Kimi => About {
                // An update would take the program away while it works.
                set: &[("KIMI_CODE_NO_AUTO_UPDATE", "1")],
                ..speaks("kimi", "Kimi Code", "kimi", "kimi login", &[2, 5], &["acp"])
            },
            Self::CodeBuddy => speaks(
                "codebuddy",
                "CodeBuddy",
                "codebuddy",
                "codebuddy",
                &[2, 121],
                &["--acp"],
            ),
            Self::Grok => speaks(
                "grok",
                "Grok",
                "grok",
                "grok login",
                &[1],
                &["agent", "stdio"],
            ),
            Self::Goose => speaks(
                "goose",
                "goose",
                "goose",
                "goose configure",
                &[1, 42],
                &["acp"],
            ),
            Self::Droid => About {
                set: &[
                    ("DROID_DISABLE_AUTO_UPDATE", "true"),
                    ("FACTORY_DROID_AUTO_UPDATE_ENABLED", "false"),
                ],
                ..speaks(
                    "droid",
                    "Droid",
                    "droid",
                    "droid",
                    &[0, 236],
                    &["exec", "--output-format", "acp"],
                )
            },
            Self::Kiro => speaks(
                "kiro",
                "Kiro",
                "kiro-cli",
                "kiro-cli login",
                &[3, 1],
                &["acp"],
            ),
            Self::Kilo => About {
                set: &[("KILO_ENABLE_QUESTION_TOOL", "false")],
                ..speaks(
                    "kilo",
                    "Kilo Code",
                    "kilo",
                    "kilo auth login",
                    &[7],
                    &["acp"],
                )
            },
            // It has no sign-in: its own page, which this opens, takes the key of an account with DeepSeek.
            Self::DeepSeek => speaks(
                "deepseek",
                "DeepSeek Harness",
                "dsh",
                "dsh web",
                &[0, 2, 2],
                &["--profile", "acp"],
            ),
        }
    }

    pub fn id(self) -> &'static str {
        self.about().id
    }
    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }
    pub fn name(self) -> &'static str {
        self.about().name
    }
    pub fn sign_in(self) -> &'static str {
        self.about().sign_in
    }
    /// Whether it has a key of the person's account instead of a sign-in, which they put into its own page.
    pub fn has_key(self) -> bool {
        self == Self::DeepSeek
    }
    pub(crate) fn command(self) -> &'static str {
        self.about().command
    }

    /// Whether this client knows how to hold it to less than it may in its person's own terminal: to reading, or to
    /// one folder. The others are used as in the terminal or not at all.
    pub fn holds(self) -> bool {
        matches!(self, Self::Codex | Self::Claude | Self::Antigravity)
    }

    /// Whether this client was tried with that version, which decides over what it may be held to. As in the terminal,
    /// it says only what is to be told when it does not start.
    ///
    /// Every newer Codex counts as tried: whether its sandbox holds is tried on this very computer each time it is
    /// looked at. The rules of the other two are only known from the versions somebody looked at.
    pub(crate) fn knows(self, version: &str) -> bool {
        !self.is_past(version)
            && match self {
                Self::Claude => version.starts_with("2.1."),
                Self::Antigravity => version.starts_with("1.6."),
                _ => true,
            }
    }
    /// Whether a version is older than the first that this client can speak with.
    pub(crate) fn is_past(self, version: &str) -> bool {
        find::order(version).as_slice() < self.about().since
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_on_the_list_once_and_can_be_started() {
        let mut seen = std::collections::HashSet::new();
        for kind in Kind::ALL {
            let about = kind.about();
            assert!(seen.insert(about.id) && Kind::of(about.id) == Some(kind));
            // The setting of an administrator writes these letters alone.
            assert!(about.id.bytes().all(|byte| byte.is_ascii_lowercase()));
            assert!(about.sign_in.starts_with(about.command));
            let other = matches!(kind, Kind::Codex | Kind::Claude);
            assert_eq!(about.acp.is_empty(), other, "{}", about.name);
        }
    }

    #[test]
    fn an_old_version_is_not_known() {
        assert!(Kind::Gemini.knows("0.74.1") && !Kind::Gemini.knows("0.9.9"));
        assert!(Kind::Copilot.knows("1.0.129") && !Kind::Copilot.knows("1.0.12"));
        assert!(Kind::Cursor.knows("2026.12.23-5a1b2c3"));
        assert!(Kind::Claude.knows("2.1.41") && !Kind::Claude.knows("2.1.22"));
        // One that is newer than what was tried is not known either, and is not told to be updated.
        assert!(Kind::Claude.is_past("2.1.22") && !Kind::Claude.is_past("3.0.1"));
        assert!(!Kind::Claude.knows("3.0.1") && !Kind::Antigravity.knows("2.0.0"));
    }
}
