use std::collections::{HashMap, HashSet};

use rayon::prelude::*;
use tree_sitter::{Node, Parser, Tree};

use super::{
    alias::Alias,
    nushell::{is_nushell_command, validate_nushell_statement},
    quoting::{quote_for_nushell, remove_bash_quotes},
};

const SUBSHELL_CD_NOTE: &str = "Runs in bash, directory changes do not persist";

const SHELL_STATE_COMMANDS: [&str; 12] = [
    ".", "alias", "cd", "export", "popd", "pushd", "set", "shopt", "source", "unalias", "unset",
    "umask",
];

const BASH_ONLY_COMMANDS: [&str; 5] = ["builtin", "command", "time", "type", "ulimit"];

const SCALAR_VARIABLES: [&str; 3] = ["HOME", "PWD", "USER"];

pub enum Conversion {
    Converted {
        statement: String,
        note: Option<&'static str>,
    },
    Failed(Vec<String>),
}

pub fn parse_bash(code: &str) -> Tree {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("Error loading Bash language");
    parser.parse(code, None).expect("Error parsing code")
}

fn descendants(node: Node) -> Vec<Node> {
    let mut nodes = vec![node];
    let mut index = 0;

    while index < nodes.len() {
        let current = nodes[index];
        nodes.extend((0..current.child_count()).filter_map(|child| current.child(child as _)));
        index += 1;
    }

    nodes
}

fn is_valid_bash(tree: &Tree) -> bool {
    let has_subshell_argument = descendants(tree.root_node()).iter().any(|node| {
        node.kind() == "subshell"
            && node
                .parent()
                .is_some_and(|parent| parent.kind() == "command")
    });

    !tree.root_node().has_error() && !has_subshell_argument
}

fn command_name_nodes<'tree>(tree: &'tree Tree) -> Vec<Node<'tree>> {
    let mut nodes = descendants(tree.root_node());
    nodes.retain(|node| node.kind() == "command_name");
    nodes.sort_by_key(|node| node.start_byte());
    nodes
}

pub fn used_commands(content: &str) -> Vec<String> {
    command_name_nodes(&parse_bash(content))
        .iter()
        .map(|node| content[node.byte_range()].to_string())
        .collect()
}

fn is_inside_substitution(node: Node) -> bool {
    std::iter::successors(node.parent(), |ancestor| ancestor.parent()).any(|ancestor| {
        matches!(
            ancestor.kind(),
            "command_substitution" | "process_substitution"
        )
    })
}

/// Expands command names that are aliases themselves, as bash does.
fn expand_aliases(
    content: &str,
    aliases: &HashMap<&str, (usize, &str)>,
    expanded_names: &HashSet<&str>,
    should_expand: &dyn Fn(usize) -> bool,
) -> String {
    let mut output = content.to_string();

    for node in command_name_nodes(&parse_bash(content)).iter().rev() {
        let Some((name, (index, body))) = aliases.get_key_value(&content[node.byte_range()]) else {
            continue;
        };
        if expanded_names.contains(name) || !should_expand(*index) {
            continue;
        }

        let mut nested_names = expanded_names.clone();
        nested_names.insert(name);
        let expansion = expand_aliases(body, aliases, &nested_names, should_expand);
        output.replace_range(node.byte_range(), &expansion);
    }

    output
}

fn is_bare_nushell_word(word: &str) -> bool {
    !word.starts_with(['^', '#', '='])
        && word
            .chars()
            .all(|c| c.is_alphanumeric() || "-_./~:=+@%,^#*?!".contains(c))
}

fn convert_expansions(node: Node, word: &str, source: &str) -> Option<String> {
    if word.contains(['\'', '\\', '(', ')', '`', '*', '?', '{', '[', '~']) {
        return None;
    }

    let mut text = word.replace('"', "");
    for expansion in descendants(node) {
        if expansion.kind() != "simple_expansion" {
            continue;
        }
        let variable = &source[expansion.byte_range()][1..];
        if !SCALAR_VARIABLES.contains(&variable) {
            return None;
        }
        text = text.replacen(
            &format!("${}", variable),
            &format!("($env.{})", variable),
            1,
        );
    }

    (!text.contains('$') || text.contains("($env.")).then(|| format!("$\"{}\"", text))
}

fn convert_word(node: Node, source: &str) -> Option<String> {
    let word = &source[node.byte_range()];
    let has_kind = |kinds: &[&str]| descendants(node).iter().any(|n| kinds.contains(&n.kind()));

    if has_kind(&[
        "ansi_c_string",
        "arithmetic_expansion",
        "brace_expression",
        "command_substitution",
        "expansion",
        "process_substitution",
        "translated_string",
    ]) {
        return None;
    }
    if has_kind(&["simple_expansion"]) {
        return convert_expansions(node, word, source);
    }
    if is_bare_nushell_word(word) {
        return Some(word.to_string());
    }

    let is_quoted = matches!(node.kind(), "string" | "raw_string");
    let has_shell_pattern = word.starts_with('~')
        || word.contains(['*', '?', '['])
        || (word.contains('{') && (word.contains(',') || word.contains("..")));
    if !is_quoted && has_shell_pattern {
        return None;
    }

    let text = remove_bash_quotes(word)?;
    match text.split_once('=') {
        Some((flag, value)) if flag.starts_with("--") && is_bare_nushell_word(flag) => {
            Some(format!("{}={}", flag, quote_for_nushell(value)))
        }
        _ => Some(quote_for_nushell(&text)),
    }
}

fn convert_simple_command(content: &str) -> Option<String> {
    let tree = parse_bash(content);
    let root = tree.root_node();
    if !is_valid_bash(&tree) || root.child_count() != 1 {
        return None;
    }

    let command = root.child(0)?;
    if command.kind() != "command" {
        return None;
    }

    let mut words = Vec::new();
    for index in 0..command.child_count() {
        let child = command.child(index as _)?;
        let text = &content[child.byte_range()];

        let word = match child.kind() {
            "command_name" if index == 0 => {
                if BASH_ONLY_COMMANDS.contains(&text) || !is_bare_nushell_word(text) {
                    return None;
                }
                text.to_string()
            }
            "word" | "number" | "string" | "raw_string" | "concatenation" | "simple_expansion" => {
                convert_word(child, content)?
            }
            _ => return None,
        };

        let follows_previous_word =
            index > 0 && !content[..child.start_byte()].ends_with(char::is_whitespace);
        if follows_previous_word {
            return None;
        }
        words.push(word);
    }

    Some(words.join(" "))
}

fn convert_with_bash(name: &str, content: &str) -> Option<(String, Option<&'static str>)> {
    let tree = parse_bash(content);
    if content.trim().is_empty() || !is_valid_bash(&tree) {
        return None;
    }

    let commands: Vec<&str> = command_name_nodes(&tree)
        .into_iter()
        .filter(|node| !is_inside_substitution(*node))
        .map(|node| &content[node.byte_range()])
        .collect();
    let only_changes_shell_state = commands
        .iter()
        .all(|command| SHELL_STATE_COMMANDS.contains(command));
    if only_changes_shell_state {
        return None;
    }

    let uses_positionals = descendants(tree.root_node()).iter().any(|node| {
        matches!(node.kind(), "simple_expansion" | "expansion")
            && content[node.byte_range()]
                .trim_start_matches(['$', '{'])
                .starts_with(|c: char| c.is_ascii_digit() || c == '@' || c == '*')
    });
    let with_arguments = format!("{} \"$@\"", content.trim_end());
    let script = if uses_positionals || !is_valid_bash(&parse_bash(&with_arguments)) {
        content
    } else {
        &with_arguments
    };

    let note = commands.contains(&"cd").then_some(SUBSHELL_CD_NOTE);

    Some((
        format!(
            "def --wrapped {} [...args] {{ ^bash -c {} {} ...$args }}",
            name,
            quote_for_nushell(script),
            quote_for_nushell(name)
        ),
        note,
    ))
}

fn convert_alias(
    alias: &Alias,
    index: usize,
    aliases: &HashMap<&str, (usize, &str)>,
) -> Conversion {
    let own_name = HashSet::from([alias.name.as_str()]);
    let content = expand_aliases(&alias.content, aliases, &own_name, &|other| other > index);
    let is_valid = |statement: &str| validate_nushell_statement(&alias.name, statement).is_valid;

    let mut candidates = Vec::new();
    let simple_command = convert_simple_command(&content);

    if let Some(command) = &simple_command {
        candidates.push((format!("alias {} = {}", alias.name, command), None));
    } else if !is_valid_bash(&parse_bash(&content)) {
        candidates.push((format!("alias {} = {}", alias.name, content), None));
    }

    if !is_nushell_command(&alias.name) {
        if let Some(command) = &simple_command {
            let command_name = command.split(' ').next().unwrap_or_default();
            if is_nushell_command(command_name) && !SHELL_STATE_COMMANDS.contains(&command_name) {
                candidates.push((format!("alias {} = ^{}", alias.name, command), None));
            }
        }

        let bash_content = expand_aliases(&alias.content, aliases, &own_name, &|_| true);
        candidates.extend(convert_with_bash(&alias.name, &bash_content));
    }

    candidates
        .into_iter()
        .find(|(statement, _)| is_valid(statement))
        .map(|(statement, note)| Conversion::Converted { statement, note })
        .unwrap_or_else(|| {
            let mut errors = alias.error_messages.clone();
            if errors.is_empty() {
                errors.push("No equivalent in Nushell".to_string());
            }
            Conversion::Failed(errors)
        })
}

/// Converts the aliases, keeping only the last definition of each name.
pub fn convert_aliases(aliases: &[Alias]) -> Vec<(&Alias, Conversion)> {
    let definitions: HashMap<&str, (usize, &str)> = aliases
        .iter()
        .enumerate()
        .map(|(index, alias)| (alias.name.as_str(), (index, alias.content.as_str())))
        .collect();

    aliases
        .par_iter()
        .enumerate()
        .filter(|(index, alias)| definitions[alias.name.as_str()].0 == *index)
        .map(|(index, alias)| (alias, convert_alias(alias, index, &definitions)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(definitions: &[(&str, &str)]) -> Vec<Option<String>> {
        let aliases: Vec<Alias> = definitions
            .iter()
            .map(|(name, content)| Alias {
                name: name.to_string(),
                content: content.to_string(),
                is_valid_nushell: false,
                error_messages: Vec::new(),
            })
            .collect();

        convert_aliases(&aliases)
            .into_iter()
            .map(|(_, conversion)| match conversion {
                Conversion::Converted { statement, .. } => Some(statement),
                Conversion::Failed(_) => None,
            })
            .collect()
    }

    fn assert_converts(name: &str, content: &str, expected: &str) {
        assert_eq!(
            convert(&[(name, content)]),
            [Some(expected.to_string())],
            "{content}"
        );
    }

    #[test]
    fn simple_commands_stay_native() {
        assert_converts("gs", "git status -s", "alias gs = git status -s");
        assert_converts("up", "cd ../..", "alias up = cd ../..");
        assert_converts(
            "glo",
            r#"git log --format="%h x" 'a b'"#,
            "alias glo = git log --format='%h x' 'a b'",
        );
        assert_converts(
            "docs",
            "cd $HOME/Documents",
            r#"alias docs = cd $"($env.HOME)/Documents""#,
        );
    }

    #[test]
    fn unsupported_builtin_usage_calls_the_external() {
        assert_converts("la", "ls -A", "alias la = ^ls -A");
    }

    #[test]
    fn bash_syntax_runs_in_bash() {
        for content in [
            "git tag | sort -V",
            "git fetch; git pull",
            "git reset --hard & git clean",
            "git push && make",
            "git checkout $(git branch | fzy)",
            "DEBUG=1 make",
            "make $FLAGS",
            "echo a > file",
            "touch {a,b}",
            "time make",
        ] {
            assert_converts(
                "x",
                content,
                &format!(
                    "def --wrapped x [...args] {{ ^bash -c '{content} \"$@\"' 'x' ...$args }}"
                ),
            );
        }
    }

    #[test]
    fn positionals_are_not_appended_twice() {
        assert_converts(
            "x",
            "echo $1 $2",
            "def --wrapped x [...args] { ^bash -c 'echo $1 $2' 'x' ...$args }",
        );
    }

    #[test]
    fn nushell_subexpressions_stay_native() {
        assert_converts(
            "dorai",
            "docker rmi (docker images -q)",
            "alias dorai = docker rmi (docker images -q)",
        );
        assert_converts(
            "chl",
            r#"cheat (cheat -l | cut -f1 -d " " | fzy)"#,
            r#"alias chl = cheat (cheat -l | cut -f1 -d " " | fzy)"#,
        );
        assert_eq!(convert(&[("grt", "cd (git root || echo .)")]), [None]);
    }

    #[test]
    fn rejects_what_only_works_in_the_current_shell() {
        assert_eq!(convert(&[("node", "source ~/init.sh")]), [None]);
        assert_eq!(convert(&[("go", "cd $(git root)")]), [None]);
    }

    #[test]
    fn does_not_replace_nushell_commands_with_externals() {
        assert_eq!(convert(&[("ls", "ls --color=auto")]), [None]);
    }

    #[test]
    fn resolves_aliases_used_by_other_aliases() {
        assert_eq!(
            convert(&[("a", "vi x"), ("vi", "nvim -u y"), ("b", "vi | copy")]),
            [
                Some("alias a = nvim -u y x".to_string()),
                Some("alias vi = nvim -u y".to_string()),
                Some(
                    "def --wrapped b [...args] { ^bash -c 'nvim -u y | copy \"$@\"' 'b' ...$args }"
                        .to_string()
                ),
            ]
        );
    }

    #[test]
    fn keeps_the_last_definition() {
        assert_eq!(
            convert(&[("a", "git status"), ("a", "git log")]),
            [Some("alias a = git log".to_string())]
        );
    }
}
