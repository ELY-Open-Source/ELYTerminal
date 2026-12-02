//! Snippets: named texts a button at the sessions column's foot types, Enter after.

use serde::{Deserialize, Serialize};

/// A text under a name, typed with Enter into the focused pane.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Snippet {
    pub name: String,
    /// One line: no control character, which would act as it is typed.
    pub text: String,
}

/// Each snippet named, once, and its text free of control characters.
pub fn check(snippets: &[Snippet]) -> anyhow::Result<()> {
    for (at, snippet) in snippets.iter().enumerate() {
        let name = &snippet.name;
        anyhow::ensure!(!name.trim().is_empty(), "a snippet has no name");
        anyhow::ensure!(
            !snippet.text.chars().any(char::is_control),
            "snippet {name} holds a control character"
        );
        anyhow::ensure!(
            !snippets[..at].iter().any(|other| &other.name == name),
            "snippets holds {name} twice"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snippet(name: &str, text: &str) -> Snippet {
        let (name, text) = (name.into(), text.into());
        Snippet { name, text }
    }

    #[test]
    fn a_snippet_is_named_once_and_holds_no_control() {
        assert!(check(&[snippet("ls", "ls -la"), snippet("empty", "")]).is_ok());
        for (snippets, why) in [
            (vec![snippet(" ", "ls")], "no name"),
            (vec![snippet("two", "ls\nrm")], "control character"),
            (vec![snippet("tab", "a\tb")], "control character"),
            (vec![snippet("c1", "a\u{9b}b")], "control character"),
            (vec![snippet("ls", "ls"), snippet("ls", "ls -l")], "twice"),
        ] {
            let error = check(&snippets).expect_err(why).to_string();
            assert!(error.contains(why), "{error}");
        }
    }
}
