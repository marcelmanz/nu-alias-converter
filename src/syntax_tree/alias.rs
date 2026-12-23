// use crate::command::arguments::DEBUG_MODE_GLOBAL;

use super::{nushell::validate_alias_with_nu_parser, quoting::remove_bash_quotes};
use rayon::prelude::*;
use tree_sitter::Node;

/// Extracts the aliases defined by an `alias` command, as name and content.
/// * `node` - The syntax tree node to extract the aliases from.
/// * `source` - The source code as a byte slice.
fn extract_aliases(node: Node, source: &[u8]) -> Vec<(String, String)> {
    let mut cursor = node.walk();
    let mut words = node
        .children(&mut cursor)
        .filter_map(|child| child.utf8_text(source).ok());

    if words.next() != Some("alias") {
        return Vec::new();
    }

    let mut words = words.filter_map(remove_bash_quotes).peekable();
    let mut aliases = Vec::new();

    while let Some(word) = words.next() {
        let Some((name, content)) = word.split_once('=') else {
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
            aliases.push((name.to_string(), content));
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
}

#[derive(Debug, PartialEq)]
pub enum DefinitionKind {
    Alias { name: String, content: String },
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

pub fn find_definitions(node: Node, source: &[u8]) -> Vec<Definition> {
    let mut definitions = Vec::new();
    collect_definitions(node, source, false, &mut definitions);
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
                Some("alias") => extract_aliases(node, source)
                    .into_iter()
                    .for_each(|(name, content)| add(DefinitionKind::Alias { name, content })),
                Some("unalias") if always_runs(node) => add(extract_unalias(node, source)),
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
                collect_definitions(child, source, in_function, definitions);
            }
        }
    }
}

pub fn validate_aliases(aliases: &mut [Alias]) {
    // Parallel validation of aliases
    aliases.par_iter_mut().for_each(|alias| {
        let validate_result =
            validate_alias_with_nu_parser(&alias.name, &alias.content);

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
    use crate::syntax_tree::convert::parse_bash;

    fn extract(code: &str) -> Vec<(String, String)> {
        find_definitions(parse_bash(code).root_node(), code.as_bytes())
            .into_iter()
            .filter_map(|definition| match definition.kind {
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
}
