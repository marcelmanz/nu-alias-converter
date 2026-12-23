// use crate::command::arguments::DEBUG_MODE_GLOBAL;

use super::{nushell::validate_alias_with_nu_parser, quoting::remove_bash_quotes};
use rayon::prelude::*;

/// Extracts the aliases defined by an `alias` command, as name and content.
/// * `node` - The syntax tree node to extract the aliases from.
/// * `source` - The source code as a byte slice.
fn extract_aliases(node: tree_sitter::Node, source: &[u8]) -> Vec<(String, String)> {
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

/// Find aliases in the given syntax tree.
/// Uses rayon for parallel processing.
pub fn find_aliases(
    cursor: &mut tree_sitter::TreeCursor,
    source: &[u8],
) -> Vec<Alias> {
    let mut aliases = Vec::new();
    // let should_debug = *DEBUG_MODE_GLOBAL.get().unwrap_or(&false);

    if !cursor.goto_first_child() {
        return aliases;
    }

    loop {
        let node = cursor.node();

        if node.kind() == "command" {
            for (name, content) in extract_aliases(node, source) {
                aliases.push(Alias {
                    name,
                    content,
                    is_valid_nushell: false, // validation will be done in parallel later
                    error_messages: Vec::new(),
                });
            }
        } // TODO: Implement alias detection inside functions
          // else if node.kind() == "function_definition" {
          //     if cursor.goto_first_child() {
          //         aliases.extend(find_aliases(cursor, source));
          //         cursor.goto_parent();
          //     }
          // }

        if !cursor.goto_next_sibling() {
            break;
        }
    }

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

    aliases
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax_tree::convert::parse_bash;

    fn extract(code: &str) -> Vec<(String, String)> {
        find_aliases(&mut parse_bash(code).walk(), code.as_bytes())
            .into_iter()
            .map(|alias| (alias.name, alias.content))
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
}
