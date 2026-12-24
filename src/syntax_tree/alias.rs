// use crate::command::arguments::DEBUG_MODE_GLOBAL;

use super::{
    dialect::Dialect, fish, nushell::validate_alias_with_nu_parser, quoting::remove_bash_quotes,
};
use rayon::prelude::*;
use tree_sitter::Node;

/// Extracts the aliases defined by a bash or zsh `alias` command.
/// * `node` - The syntax tree node to extract the aliases from.
/// * `source` - The source code as a byte slice.
fn extract_aliases(node: Node, source: &[u8], dialect: Dialect) -> Vec<DefinitionKind> {
    let mut cursor = node.walk();
    let mut words = node
        .children(&mut cursor)
        .filter_map(|child| child.utf8_text(source).ok());

    if words.next() != Some("alias") {
        return Vec::new();
    }

    let mut words = words.filter_map(remove_bash_quotes).peekable();
    let mut aliases = Vec::new();
    let mut zsh_options = String::new();

    while let Some(word) = words.next() {
        let Some((name, content)) = word.split_once('=') else {
            if dialect == Dialect::Zsh && word.starts_with('-') {
                zsh_options.push_str(&word);
            }
            continue;
        };
        // This happens in cases like this:
        // alias la= 'ls -A'
        let content = if content.is_empty() {
            words.next_if(|next| !next.contains('='))
        } else {
            Some(content.to_string())
        };

        if let Some(content) = content {
            let name = name.to_string();
            let unsupported_type = if zsh_options.contains('g') {
                Some("global")
            } else if zsh_options.contains('s') {
                Some("suffix")
            } else {
                None
            };

            aliases.push(match unsupported_type {
                Some(alias_type) => DefinitionKind::Unsupported {
                    name,
                    content,
                    reason: format!("Nushell has no {alias_type} aliases"),
                },
                None => DefinitionKind::Alias { name, content },
            });
        }
    }

    aliases
}

#[derive(Debug, Clone)]
pub struct Alias {
    pub name:             String,
    pub content:          String,
    pub is_valid_nushell: bool,
    pub error_messages:   Vec<String>,
    pub dialect:          Dialect,
    pub unsupported:      Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum DefinitionKind {
    Alias {
        name:    String,
        content: String,
    },
    Unsupported {
        name:    String,
        content: String,
        reason:  String,
    },
    Unalias(Vec<String>),
    UnaliasAll,
    Source(String),
}

#[derive(Debug, PartialEq)]
pub struct Definition {
    pub kind:        DefinitionKind,
    pub in_function: bool,
}

fn always_runs(node: Node) -> bool {
    let mut current = node;

    while let Some(parent) = current.parent() {
        match parent.kind() {
            "program" => return true,
            "redirected_statement" => {}
            "list" if parent.child(0) == Some(current) => {}
            _ => return false,
        }
        current = parent;
    }

    false
}

fn extract_unalias(node: Node, source: &[u8]) -> DefinitionKind {
    let mut cursor = node.walk();
    let names: Vec<String> = node
        .children(&mut cursor)
        .skip(1)
        .filter_map(|child| child.utf8_text(source).ok())
        .filter_map(remove_bash_quotes)
        .collect();

    if names.iter().any(|name| name == "-a") {
        DefinitionKind::UnaliasAll
    } else {
        DefinitionKind::Unalias(names)
    }
}

pub fn find_definitions(node: Node, source: &[u8], dialect: Dialect) -> Vec<Definition> {
    let mut definitions = Vec::new();
    collect_definitions(node, source, dialect, false, &mut definitions);
    definitions
}

fn runs_in_subshell(kind: &str) -> bool {
    matches!(
        kind,
        "subshell" | "command_substitution" | "process_substitution" | "pipeline"
    )
}

fn collect_definitions(
    node: Node,
    source: &[u8],
    dialect: Dialect,
    in_function: bool,
    definitions: &mut Vec<Definition>,
) {
    let mut add = |kind| definitions.push(Definition { kind, in_function });

    match node.kind() {
        "command" => {
            let command_name = node
                .child_by_field_name("name")
                .and_then(|name| name.utf8_text(source).ok());

            match command_name {
                Some("alias") if dialect == Dialect::Fish => {
                    fish::extract_alias(node, source).into_iter().for_each(add);
                }
                Some("abbr") if dialect == Dialect::Fish => {
                    fish::extract_abbreviation(node, source)
                        .into_iter()
                        .for_each(add);
                }
                Some("functions") if dialect == Dialect::Fish && always_runs(node) => {
                    fish::extract_erased_functions(node, source)
                        .into_iter()
                        .for_each(add);
                }
                Some("alias") => extract_aliases(node, source, dialect)
                    .into_iter()
                    .for_each(add),
                Some("unalias") if dialect != Dialect::Fish && always_runs(node) => {
                    add(extract_unalias(node, source))
                }
                Some("source" | ".") => {
                    let path = node
                        .child_by_field_name("argument")
                        .and_then(|argument| argument.utf8_text(source).ok());
                    if let Some(path) = path {
                        add(DefinitionKind::Source(path.to_string()));
                    }
                }
                _ => {}
            }
        }
        kind if runs_in_subshell(kind) => {}
        kind => {
            let in_function = in_function || kind == "function_definition";
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                collect_definitions(child, source, dialect, in_function, definitions);
            }
        }
    }
}

pub fn validate_aliases(aliases: &mut [Alias]) {
    // Parallel validation of aliases
    aliases.par_iter_mut().for_each(|alias| {
        let validate_result = validate_alias_with_nu_parser(&alias.name, &alias.content);

        // This might not be useful for the end user
        // if should_debug {
        //     println!(
        //         "PARSED({}): Alias is {}",
        //         alias.name,
        //         if validate_result.is_valid {
        //             "valid"
        //         } else {
        //             "invalid"
        //         }
        //     );
        // }

        alias.is_valid_nushell = validate_result.is_valid;
        alias.error_messages = validate_result.error_messages;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find_definitions_in(dialect: Dialect, code: &str) -> Vec<DefinitionKind> {
        find_definitions(dialect.parse(code).root_node(), code.as_bytes(), dialect)
            .into_iter()
            .map(|definition| definition.kind)
            .collect()
    }

    fn alias(name: &str, content: &str) -> DefinitionKind {
        DefinitionKind::Alias {
            name:    name.to_string(),
            content: content.to_string(),
        }
    }

    fn unsupported(name: &str, content: &str, reason: &str) -> DefinitionKind {
        DefinitionKind::Unsupported {
            name:    name.to_string(),
            content: content.to_string(),
            reason:  reason.to_string(),
        }
    }

    fn extract(code: &str) -> Vec<(String, String)> {
        find_definitions_in(Dialect::Bash, code)
            .into_iter()
            .filter_map(|definition| match definition {
                DefinitionKind::Alias { name, content } => Some((name, content)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn extracts_nested_quotes() {
        assert_eq!(
            extract(r#"alias glast="git log --pretty=format:"%h" HEAD^..HEAD""#),
            [(
                "glast".to_string(),
                "git log --pretty=format:%h HEAD^..HEAD".to_string()
            )]
        );
    }

    #[test]
    fn extracts_every_definition_of_a_command() {
        assert_eq!(
            extract("alias a=ls \"..\"='cd ..'"),
            [
                ("a".to_string(), "ls".to_string()),
                ("..".to_string(), "cd ..".to_string())
            ]
        );
    }

    #[test]
    fn extracts_nested_aliases_in_order() {
        let code = "
            alias a=1
            if true; then alias b=2; else alias c=3; fi
            [ -f x ] && alias d=4
            for i in 1; do { alias e=5; }; done
            case x in y) alias f=6 ;; esac
            fn() { alias g=7; }
            alias h=8
        ";
        let names: Vec<String> = extract(code).into_iter().map(|(name, _)| name).collect();

        assert_eq!(names, ["a", "b", "c", "d", "e", "f", "g", "h"]);
    }

    #[test]
    fn skips_aliases_defined_in_subshells() {
        assert_eq!(
            extract("(alias a=1); echo $(alias b=2); alias c=3 | cat"),
            []
        );
    }

    #[test]
    fn extracts_zsh_alias_types() {
        assert_eq!(
            find_definitions_in(
                Dialect::Zsh,
                "alias -r a='git a'\nalias -g G='| grep'\nalias -s md=nvim"
            ),
            [
                alias("a", "git a"),
                unsupported("G", "| grep", "Nushell has no global aliases"),
                unsupported("md", "nvim", "Nushell has no suffix aliases"),
            ]
        );
    }

    #[test]
    fn extracts_fish_definitions() {
        let code = "
            alias a 'git a'
            alias b='git b'
            alias --save c \"git \\$c\"
            abbr -a d git d
            abbr --add --position command -- e 'git e'
            abbr f git f
            abbr --erase a
            abbr -a --position anywhere G '| grep'
            if status is-interactive
                alias g 'git g'
            end
            functions -e a
            source ~/x.fish
        ";

        assert_eq!(
            find_definitions_in(Dialect::Fish, code),
            [
                alias("a", "git a"),
                alias("b", "git b"),
                alias("c", "git $c"),
                alias("d", "git d"),
                alias("e", "git e"),
                alias("f", "git f"),
                unsupported(
                    "G",
                    "| grep",
                    "Nushell has no equivalent for abbr --position anywhere"
                ),
                alias("g", "git g"),
                DefinitionKind::Unalias(vec!["-e".to_string(), "a".to_string()]),
                DefinitionKind::Source("~/x.fish".to_string()),
            ]
        );
    }
}
