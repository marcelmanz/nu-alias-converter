use tree_sitter::Node;

use super::{alias::DefinitionKind, quoting::remove_fish_quotes};

fn arguments(command: Node, source: &[u8]) -> Vec<String> {
    let mut cursor = command.walk();
    command
        .children_by_field_name("argument", &mut cursor)
        .filter_map(|argument| argument.utf8_text(source).ok())
        .filter_map(remove_fish_quotes)
        .collect()
}

/// <https://fishshell.com/docs/current/cmds/alias.html>
pub fn extract_alias(command: Node, source: &[u8]) -> Option<DefinitionKind> {
    let mut words = arguments(command, source);
    words.retain(|word| !matches!(word.as_str(), "-s" | "--save" | "--"));

    let (name, content) = match words.as_slice() {
        [definition] => definition.split_once('=')?,
        [name, content] => (name.as_str(), content.as_str()),
        _ => return None,
    };

    Some(DefinitionKind::Alias {
        name:    name.to_string(),
        content: content.to_string(),
    })
}

/// <https://fishshell.com/docs/current/cmds/abbr.html>
pub fn extract_abbreviation(command: Node, source: &[u8]) -> Option<DefinitionKind> {
    let mut words = arguments(command, source).into_iter().peekable();
    let mut unsupported_option = None;

    while let Some(option) = words.next_if(|word| word.starts_with('-')) {
        let (flag, inline_value) = match option.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_string())),
            None => (option.as_str(), None),
        };

        match flag {
            "--" => break,
            "-a" | "--add" | "-g" | "--global" | "-U" | "--universal" => {}
            "-p" | "--position" => {
                if inline_value.or_else(|| words.next()).as_deref() != Some("command") {
                    unsupported_option = Some("--position anywhere");
                }
            }
            "-r" | "--regex" | "-f" | "--function" | "-c" | "--command" => {
                if inline_value.is_none() {
                    words.next();
                }
                unsupported_option = Some("--regex, --function or --command");
            }
            "--set-cursor" => unsupported_option = Some("--set-cursor"),
            _ => return None,
        }
    }

    let name = words.next()?;
    let content = words.collect::<Vec<_>>().join(" ");

    match unsupported_option {
        Some(option) => Some(DefinitionKind::Unsupported {
            name,
            content,
            reason: format!("Nushell has no equivalent for abbr {option}"),
        }),
        None if content.is_empty() => None,
        None => Some(DefinitionKind::Alias { name, content }),
    }
}

pub fn extract_erased_functions(command: Node, source: &[u8]) -> Option<DefinitionKind> {
    let words = arguments(command, source);
    words
        .iter()
        .any(|word| word == "-e" || word == "--erase")
        .then_some(DefinitionKind::Unalias(words))
}
