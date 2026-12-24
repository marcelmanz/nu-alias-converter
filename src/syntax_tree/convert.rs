use std::collections::{HashMap, HashSet};

use rayon::prelude::*;
use tree_sitter::{Node, Tree};

use super::{
    alias::Alias,
    builtins::behaves_like_external,
    dialect::Dialect,
    nushell::{is_nushell_command, validate_nushell_statement},
    quoting::quote_for_nushell,
};

const SHELL_STATE_COMMANDS: [&str; 13] = [
    ".",
    "alias",
    "cd",
    "export",
    "functions",
    "popd",
    "pushd",
    "set",
    "shopt",
    "source",
    "unalias",
    "unset",
    "umask",
];

const SHELL_ONLY_COMMANDS: [&str; 5] = ["builtin", "command", "time", "type", "ulimit"];

const SCALAR_VARIABLES: [&str; 3] = ["HOME", "PWD", "USER"];

const VARIABLE_KINDS: [&str; 2] = ["simple_expansion", "variable_expansion"];

pub enum Conversion {
    Converted {
        statement: String,
        note:      Option<String>,
    },
    Failed(Vec<String>),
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

fn is_valid_script(tree: &Tree) -> bool {
    let has_subshell_argument = descendants(tree.root_node()).iter().any(|node| {
        node.kind() == "subshell"
            && node
                .parent()
                .is_some_and(|parent| parent.kind() == "command")
    });

    !tree.root_node().has_error() && !has_subshell_argument
}

fn command_name_nodes<'tree>(tree: &'tree Tree) -> Vec<Node<'tree>> {
    let mut nodes: Vec<Node> = descendants(tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "command")
        .filter_map(|command| command.child_by_field_name("name"))
        .collect();
    nodes.sort_by_key(|node| node.start_byte());
    nodes
}

pub fn used_commands(content: &str, dialect: Dialect) -> Vec<String> {
    command_name_nodes(&dialect.parse(content))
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

/// Expands command names that are aliases themselves, as shells do.
fn expand_aliases(
    content: &str,
    dialect: Dialect,
    aliases: &HashMap<&str, (usize, &Alias)>,
    expanded_names: &HashSet<&str>,
    should_expand: &dyn Fn(usize) -> bool,
) -> String {
    let mut output = content.to_string();

    for node in command_name_nodes(&dialect.parse(content)).iter().rev() {
        let Some((name, (index, alias))) = aliases.get_key_value(&content[node.byte_range()])
        else {
            continue;
        };
        if expanded_names.contains(name) || alias.dialect != dialect || !should_expand(*index) {
            continue;
        }

        let mut nested_names = expanded_names.clone();
        nested_names.insert(name);
        let expansion = expand_aliases(
            &alias.content,
            dialect,
            aliases,
            &nested_names,
            should_expand,
        );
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
        if !VARIABLE_KINDS.contains(&expansion.kind()) {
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

fn convert_word(node: Node, source: &str, dialect: Dialect) -> Option<String> {
    let word = &source[node.byte_range()];
    let has_kind = |kinds: &[&str]| descendants(node).iter().any(|n| kinds.contains(&n.kind()));

    if has_kind(&[
        "ansi_c_string",
        "arithmetic_expansion",
        "brace_expansion",
        "brace_expression",
        "command_substitution",
        "expansion",
        "list_element_access",
        "process_substitution",
        "translated_string",
    ]) {
        return None;
    }
    if has_kind(&VARIABLE_KINDS) {
        return convert_expansions(node, word, source);
    }
    if is_bare_nushell_word(word) {
        return Some(word.to_string());
    }

    let is_quoted = matches!(
        node.kind(),
        "string" | "raw_string" | "single_quote_string" | "double_quote_string"
    );
    let has_shell_pattern = word.starts_with('~')
        || word.contains(['*', '?', '['])
        || (word.contains('{') && (word.contains(',') || word.contains("..")));
    if !is_quoted && has_shell_pattern {
        return None;
    }

    let text = dialect.remove_quotes(word)?;
    match text.split_once('=') {
        Some((flag, value)) if flag.starts_with("--") && is_bare_nushell_word(flag) => {
            Some(format!("{}={}", flag, quote_for_nushell(value)))
        }
        _ => Some(quote_for_nushell(&text)),
    }
}

fn convert_simple_command(content: &str, dialect: Dialect) -> Option<Vec<String>> {
    let content = content.trim();
    let tree = dialect.parse(content);
    let root = tree.root_node();
    let is_terminator = |index: usize| {
        root.child(index as _)
            .is_some_and(|child| child.kind() == "\n" || child.byte_range().is_empty())
    };
    if !is_valid_script(&tree) || !(1..root.child_count()).all(is_terminator) {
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
            _ if index == 0 => {
                let is_variable_prefix = text.contains('=');
                if SHELL_ONLY_COMMANDS.contains(&text)
                    || is_variable_prefix
                    || !is_bare_nushell_word(text)
                {
                    return None;
                }
                text.to_string()
            }
            "word" | "number" | "string" | "raw_string" | "concatenation" | "simple_expansion" => {
                convert_word(child, content, dialect)?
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

    Some(words)
}

fn convert_with_shell(
    name: &str,
    content: &str,
    dialect: Dialect,
) -> Option<(String, Option<String>)> {
    let content = match dialect {
        Dialect::Fish => content.trim().trim_end_matches(';'),
        Dialect::Bash | Dialect::Zsh => content,
    };
    let tree = dialect.parse(content);
    let first_word = content.split_whitespace().next()?;
    let is_parsed = is_valid_script(&tree);
    let may_be_another_shell = dialect == Dialect::Bash;
    if !is_parsed && (may_be_another_shell || SHELL_STATE_COMMANDS.contains(&first_word)) {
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
    if is_parsed && only_changes_shell_state {
        return None;
    }

    let uses_positionals = descendants(tree.root_node()).iter().any(|node| {
        let is_expansion = node.kind() == "expansion" || VARIABLE_KINDS.contains(&node.kind());
        let variable = content
            .get(node.byte_range())
            .unwrap_or_default()
            .trim_start_matches(['$', '{']);

        is_expansion
            && match dialect {
                Dialect::Fish => variable.starts_with("argv"),
                Dialect::Bash | Dialect::Zsh => {
                    variable.starts_with(|c: char| c.is_ascii_digit() || c == '@' || c == '*')
                }
            }
    });
    let with_arguments = format!("{} {}", content.trim_end(), dialect.arguments_variable());
    let is_fish_background_job = dialect == Dialect::Fish && content.ends_with('&');
    let script = if uses_positionals
        || is_fish_background_job
        || (is_parsed && !is_valid_script(&dialect.parse(&with_arguments)))
    {
        content
    } else {
        &with_arguments
    };

    let note = commands.contains(&"cd").then(|| {
        format!(
            "Runs in {}, directory changes do not persist",
            dialect.name()
        )
    });

    Some((
        format!(
            "def --wrapped {} [...args] {{ {} }}",
            name,
            dialect.nushell_call(name, script)
        ),
        note,
    ))
}

fn convert_alias(
    alias: &Alias,
    index: usize,
    aliases: &HashMap<&str, (usize, &Alias)>,
) -> Conversion {
    if let Some(reason) = &alias.unsupported {
        return Conversion::Failed(vec![reason.clone()]);
    }

    let dialect = alias.dialect;
    let own_name = HashSet::from([alias.name.as_str()]);
    let content = expand_aliases(&alias.content, dialect, aliases, &own_name, &|other| {
        other > index
    });
    let is_valid = |statement: &str| validate_nushell_statement(&alias.name, statement).is_valid;

    let mut candidates = Vec::new();
    let simple_command = convert_simple_command(&content, dialect);

    if let Some(words) = &simple_command {
        let command_name = words[0].as_str();
        let is_converted_alias = || {
            aliases
                .get(command_name)
                .is_some_and(|(other, definition)| {
                    *other < index
                        && matches!(
                            convert_alias(definition, *other, aliases),
                            Conversion::Converted { .. }
                        )
                })
        };
        if !is_nushell_command(command_name)
            || SHELL_STATE_COMMANDS.contains(&command_name)
            || behaves_like_external(command_name, &words[1..])
            || is_converted_alias()
        {
            candidates.push((format!("alias {} = {}", alias.name, words.join(" ")), None));
        }
    } else if dialect == Dialect::Bash && !is_valid_script(&dialect.parse(&content)) {
        candidates.push((format!("alias {} = {}", alias.name, content), None));
    }

    if !is_nushell_command(&alias.name) {
        if let Some(words) = &simple_command {
            let command_name = words[0].as_str();
            if is_nushell_command(command_name) && !SHELL_STATE_COMMANDS.contains(&command_name) {
                candidates.push((format!("alias {} = ^{}", alias.name, words.join(" ")), None));
            }
        }

        let expanded_content =
            expand_aliases(&alias.content, dialect, aliases, &own_name, &|_| true);
        candidates.extend(convert_with_shell(&alias.name, &expanded_content, dialect));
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
    let definitions: HashMap<&str, (usize, &Alias)> = aliases
        .iter()
        .enumerate()
        .filter(|(_, alias)| alias.unsupported.is_none())
        .map(|(index, alias)| (alias.name.as_str(), (index, alias)))
        .collect();

    aliases
        .par_iter()
        .enumerate()
        .filter(|(index, alias)| {
            alias.unsupported.is_some() || definitions[alias.name.as_str()].0 == *index
        })
        .map(|(index, alias)| (alias, convert_alias(alias, index, &definitions)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(definitions: &[(&str, &str)]) -> Vec<Option<String>> {
        convert_from(Dialect::Bash, definitions)
    }

    fn convert_from(dialect: Dialect, definitions: &[(&str, &str)]) -> Vec<Option<String>> {
        let aliases: Vec<Alias> = definitions
            .iter()
            .map(|(name, content)| Alias {
                name: name.to_string(),
                content: content.to_string(),
                is_valid_nushell: false,
                error_messages: Vec::new(),
                dialect,
                unsupported: None,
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
        assert_converts("lt", "ls -lt", "alias lt = ^ls -lt");
        assert_converts("k9", "kill -9", "alias k9 = ^kill -9");
        assert_converts("today", "date", "alias today = ^date");
    }

    #[test]
    fn builtins_with_matching_flags_stay_native() {
        assert_converts("ll", "ls -la", "alias ll = ls -la");
        assert_converts("rm", "rm -i", "alias rm = rm -i");
        assert_converts("reload", "exec zsh -l", "alias reload = exec zsh -l");
    }

    #[test]
    fn names_of_converted_aliases_are_not_builtins() {
        assert_eq!(
            convert(&[("ls", "eza"), ("lt", "ls -t")]),
            [
                Some("alias ls = eza".to_string()),
                Some("alias lt = ls -t".to_string()),
            ]
        );
        assert_eq!(
            convert(&[("ls", "ls -h"), ("lt", "ls -t")]),
            [None, Some("alias lt = ^ls -t".to_string())]
        );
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

    #[test]
    fn zsh_syntax_runs_in_zsh() {
        assert_eq!(
            convert_from(Dialect::Zsh, &[("a", "git status -s"), ("b", "a | cat")]),
            [
                Some("alias a = git status -s".to_string()),
                Some(
                    "def --wrapped b [...args] { ^zsh -fc 'git status -s | cat \"$@\"' 'b' ...$args }"
                        .to_string()
                ),
            ]
        );
    }

    #[test]
    fn converts_simple_fish_commands() {
        assert_eq!(
            convert_from(
                Dialect::Fish,
                &[
                    ("a", "git log --format='%h x'"),
                    ("b", "nvim ~/x $HOME/y"),
                    ("c", "ls -A"),
                ]
            ),
            [
                Some("alias a = git log --format='%h x'".to_string()),
                Some("alias b = nvim ~/x $\"($env.HOME)/y\"".to_string()),
                Some("alias c = ^ls -A".to_string()),
            ]
        );
    }

    #[test]
    fn fish_syntax_runs_in_fish() {
        for (content, script) in [
            ("git a; and git b", "git a; and git b $argv"),
            ("git a && git b;", "git a && git b $argv"),
            ("git a | cat", "git a | cat $argv"),
            ("git rm (git ls-files -d)", "git rm (git ls-files -d) $argv"),
            ("FOO=1 git a", "FOO=1 git a $argv"),
            ("git a $argv[1]", "git a $argv[1]"),
            ("git a &", "git a &"),
            ("git a > f", "git a > f $argv"),
            ("git diff HEAD^", "git diff HEAD^ $argv"),
        ] {
            assert_eq!(
                convert_from(Dialect::Fish, &[("x", content)]),
                [Some(format!(
                    "def --wrapped x [...args] {{ ^fish --no-config -c '{script}' -- ...$args }}"
                ))]
            );
        }
    }

    #[test]
    fn rejects_unparsed_scripts_that_change_the_shell() {
        assert_eq!(convert_from(Dialect::Fish, &[("x", "cd HEAD^")]), [None]);
    }
}
