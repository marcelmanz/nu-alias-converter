use std::path::Path;

use tree_sitter::{Parser, Tree};

use super::quoting::{quote_for_nushell, remove_bash_quotes, remove_fish_quotes};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dialect {
    Bash,
    Zsh,
    Fish,
}

impl Dialect {
    pub fn detect(path: &Path, code: &str) -> Self {
        let extension = path.extension().and_then(|extension| extension.to_str());
        match extension {
            Some("fish") => return Self::Fish,
            Some("zsh") => return Self::Zsh,
            Some("sh" | "bash") => return Self::Bash,
            _ => {}
        }

        let name = path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        if name.starts_with(".zsh") || matches!(&*name, ".zprofile" | "zshrc" | "zprofile") {
            return Self::Zsh;
        }

        match code.lines().next().filter(|line| line.starts_with("#!")) {
            Some(shebang) if shebang.contains("fish") => Self::Fish,
            Some(shebang) if shebang.contains("zsh") => Self::Zsh,
            _ => Self::Bash,
        }
    }

    /// Zsh is parsed with the bash grammar.
    pub fn parse(self, code: &str) -> Tree {
        let mut parser = Parser::new();

        if self == Self::Fish {
            parser
                .set_language(&tree_sitter_fish::language())
                .expect("Error loading Fish language");
            // The grammar reports an error when the last line is not terminated
            parser.parse(format!("{code}\n"), None)
        } else {
            parser
                .set_language(&tree_sitter_bash::LANGUAGE.into())
                .expect("Error loading Bash language");
            parser.parse(code, None)
        }
        .expect("Error parsing code")
    }

    pub fn remove_quotes(self, word: &str) -> Option<String> {
        match self {
            Self::Fish => remove_fish_quotes(word),
            Self::Bash | Self::Zsh => remove_bash_quotes(word),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Bash => "bash",
            Self::Zsh => "zsh",
            Self::Fish => "fish",
        }
    }

    pub fn arguments_variable(self) -> &'static str {
        match self {
            Self::Bash | Self::Zsh => "\"$@\"",
            Self::Fish => "$argv",
        }
    }

    pub fn nushell_call(self, name: &str, script: &str) -> String {
        let script = quote_for_nushell(script);
        let name = quote_for_nushell(name);

        match self {
            Self::Bash => format!("^bash -c {script} {name} ...$args"),
            Self::Zsh => format!("^zsh -fc {script} {name} ...$args"),
            Self::Fish => format!("^fish --no-config -c {script} -- ...$args"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_the_dialect() {
        let cases = [
            ("config.fish", "", Dialect::Fish),
            ("a.zsh", "", Dialect::Zsh),
            (".zshrc", "", Dialect::Zsh),
            (".bash_aliases", "", Dialect::Bash),
            ("a.sh", "#!/bin/zsh", Dialect::Bash),
            ("aliases", "#!/usr/bin/env fish\n", Dialect::Fish),
            ("aliases", "#!/bin/zsh\n", Dialect::Zsh),
            ("aliases", "alias a=fish", Dialect::Bash),
        ];

        for (path, code, expected) in cases {
            assert_eq!(Dialect::detect(Path::new(path), code), expected, "{path}");
        }
    }
}
