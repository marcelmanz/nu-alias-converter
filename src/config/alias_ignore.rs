use std::{collections::HashSet, env, fs, path::PathBuf};

use crate::command::arguments::DEBUG_MODE_GLOBAL;

/// Represents the result of parsing the `.aliasignore` file.
/// * `alias_ignores` - A set of alias names to ignore.
/// * `command_ignores` - A list of command names to ignore.
pub struct AliasIgnoreResult {
    pub alias_ignores:   HashSet<String>,
    pub command_ignores: Vec<String>,
}

fn ignore_file_directories() -> Vec<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|home| home.join(".config")));

    [
        Some(PathBuf::from(".")),
        home,
        config.map(|config| config.join("nushell")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Parses the first `.aliasignore` file found and returns the result.
pub fn get_ignore_set() -> Option<AliasIgnoreResult> {
    let ignore_file = ignore_file_directories()
        .iter()
        .find_map(|directory| fs::read_to_string(directory.join(".aliasignore")).ok());
    let should_debug = *DEBUG_MODE_GLOBAL.get().unwrap_or(&false);

    match ignore_file {
        Some(file_content) => {
            let mut alias_ignores = HashSet::new();
            let mut command_ignores = Vec::new();

            for line in file_content.lines().map(str::trim) {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }

                let first_char = line.chars().next();
                let alias_name = line.trim_start_matches('!').to_string();

                if first_char == Some('!') {
                    if should_debug {
                        println!(
                            "IGNORE_CMD({}): Command ignored from alias list",
                            alias_name
                        );
                    }
                    command_ignores.push(alias_name);
                } else {
                    if should_debug {
                        println!(
                            "IGNORE({}): Alias ignored from alias list",
                            alias_name
                        );
                    }

                    alias_ignores.insert(alias_name);
                }
            }

            Some(AliasIgnoreResult {
                alias_ignores,
                command_ignores,
            })
        }
        None => None,
    }
}
