use crate::command::arguments::DEBUG_MODE_GLOBAL;
use crate::syntax_tree::alias::{find_definitions, validate_aliases, Alias, DefinitionKind};
use crate::syntax_tree::dialect::Dialect;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

// Validate the file path
// * `file_path` - The path to the file to be validated
// # Returns
// A boolean value indicating whether the file path is valid or not
fn validate_file_path(file_path: &PathBuf) -> bool {
    let valid_extension = file_path
        .extension()
        .map(|ext| ext == "sh" || ext == "bash" || ext == "zsh" || ext == "fish")
        .unwrap_or(false);

    let full_path = file_path.to_string_lossy();

    let valid_full_path = full_path == "/etc/profile"
        || full_path == "/etc/bash.bashrc"
        || full_path == "/etc/zsh/zshrc"
        || full_path == "/etc/zsh/zprofile"
        || full_path == "/etc/zshrc"
        || full_path == "/etc/bashrc";

    let valid_name = file_path
        .file_name()
        .map(|name| {
            let name = name.to_string_lossy();

            if name.starts_with(".bash_history") || name.starts_with(".zsh_history") {
                return false;
            }

            name.starts_with(".bash")
                || name.starts_with(".zsh")
                || name.ends_with(".env")
                || name == ".profile"
                || name == ".aliases"
                || name == ".shellrc"
        })
        .unwrap_or(false);

    valid_full_path || valid_extension || valid_name
}

fn resolve_source_path(argument: &str, sourcing_file: &Path, dialect: Dialect) -> Option<PathBuf> {
    let home = || env::var_os("HOME").map(PathBuf::from);

    if let Some(path) = argument.strip_prefix("~/") {
        return Some(home()?.join(dialect.remove_quotes(path)?));
    }

    let path = dialect.remove_quotes(argument)?;
    let home_relative = path
        .strip_prefix("$HOME/")
        .or_else(|| path.strip_prefix("${HOME}/"));

    if home_relative.unwrap_or(&path).contains(['$', '`']) || argument.starts_with(['<', '>']) {
        return None;
    }

    match home_relative {
        Some(path) => Some(home()?.join(path)),
        None => Some(sourcing_file.parent()?.join(path)),
    }
}

fn collect_aliases(
    file_path: &Path,
    sourcing_dialect: Option<Dialect>,
    in_function: bool,
    files_being_read: &mut Vec<PathBuf>,
    aliases: &mut Vec<Alias>,
) -> io::Result<()> {
    let should_debug = *DEBUG_MODE_GLOBAL.get().unwrap_or(&false);

    let canonical_path = fs::canonicalize(file_path)?;
    let bytes = fs::read(file_path)?;
    let code = String::from_utf8_lossy(&bytes);

    if files_being_read.contains(&canonical_path) {
        return Ok(());
    }
    if should_debug {
        println!("Processing valid file: {}", file_path.display());
    }
    files_being_read.push(canonical_path);

    let dialect = sourcing_dialect.unwrap_or_else(|| Dialect::detect(file_path, &code));
    let tree = dialect.parse(&code);

    for definition in find_definitions(tree.root_node(), code.as_bytes(), dialect) {
        let in_function = in_function || definition.in_function;

        match definition.kind {
            DefinitionKind::Alias { name, content } => {
                let is_defined = aliases
                    .iter()
                    .any(|alias| alias.name == name && alias.unsupported.is_none());
                if !(in_function && is_defined) {
                    aliases.push(Alias {
                        name,
                        content,
                        is_valid_nushell: false, // validation will be done in parallel later
                        error_messages: Vec::new(),
                        dialect,
                        unsupported: None,
                    });
                }
            }
            DefinitionKind::Unsupported {
                name,
                content,
                reason,
            } => aliases.push(Alias {
                name,
                content,
                is_valid_nushell: false,
                error_messages: Vec::new(),
                dialect,
                unsupported: Some(reason),
            }),
            DefinitionKind::Unalias(names) => {
                aliases.retain(|alias| !names.contains(&alias.name));
            }
            DefinitionKind::UnaliasAll => aliases.clear(),
            DefinitionKind::Source(argument) => {
                let path = resolve_source_path(&argument, file_path, dialect)
                    .filter(|path| path.is_file());
                match path {
                    Some(path) => {
                        let result = collect_aliases(
                            &path,
                            Some(dialect),
                            in_function,
                            files_being_read,
                            aliases,
                        );
                        if let (Err(e), true) = (result, should_debug) {
                            eprintln!("ERROR_READING({}): {:?}", path.display(), e);
                        }
                    }
                    None if should_debug => {
                        println!("SKIPPED_SOURCE({}): {}", file_path.display(), argument);
                    }
                    None => {}
                }
            }
        }
    }

    files_being_read.pop();
    Ok(())
}

/// Processes a single file, and the files it sources, to extract aliases.
///
/// * `file_path` - The path to the file to be processed.
///
/// # Returns
/// A vector of `Alias` instances extracted from the file.
pub fn process_file(file_path: PathBuf) -> io::Result<Vec<Alias>> {
    let mut aliases = Vec::new();
    collect_aliases(&file_path, None, false, &mut Vec::new(), &mut aliases)?;
    validate_aliases(&mut aliases);
    Ok(aliases)
}

/// Processes all files in a directory to extract aliases.
///
/// * `dir_path` - The path to the directory to be processed.
///
/// # Returns
/// A vector of `Alias` instances extracted from all files in the directory.
pub fn process_dir(dir_path: PathBuf) -> io::Result<Vec<Alias>> {
    let files = fs::read_dir(dir_path)?;

    let mut all_aliases = Vec::new();

    let mut paths: Vec<PathBuf> = files
        .map(|file| file.map(|file| file.path()))
        .collect::<io::Result<_>>()?;
    paths.sort();

    let mut last_error = None;
    let mut has_read_file = false;

    for path in paths {
        if path.is_file() && validate_file_path(&path) {
            match process_file(path.clone()) {
                Ok(aliases) => {
                    has_read_file = true;
                    all_aliases.extend(aliases);
                }
                Err(e) => {
                    eprintln!("Skipped {}: {}", path.display(), e);
                    last_error = Some(e);
                }
            }
        }
    }

    match last_error {
        Some(e) if !has_read_file => Err(e),
        _ => Ok(all_aliases),
    }
}

/// Processes a file or directory path to extract aliases.
///
/// * `file_path` - The path to the file or directory to be processed.
///
/// # Returns
/// A vector of `Alias` instances extracted from the file or directory.
pub fn process_path(file_path: PathBuf) -> io::Result<Vec<Alias>> {
    if file_path.is_dir() {
        process_dir(file_path)
    } else {
        process_file(file_path)
    }
}

// Write boilerplate tests
#[cfg(test)]
mod tests {
    mod should_pass {
        use super::super::*;
        use crate::syntax_tree::convert::{convert_aliases, Conversion};

        #[test]
        fn extracts_aliases_from_file() {
            let file_path = PathBuf::from("./src/test/examples/.bash_aliases");
            let aliases = process_path(file_path).unwrap();
            assert_eq!(aliases.len(), 8);
            assert_eq!(aliases[7].name, "greet");
            assert_eq!(aliases[1].name, "ll");
            assert_eq!(aliases[1].content, "ls -l");
            assert_eq!(aliases[2].name, "abc!");
            assert_eq!(aliases[2].content, "echo String with special characters");
            assert_eq!(aliases[4].name, "gitlog");
            assert_eq!(
                aliases[4].content,
                "git log --graph --oneline --decorate --all"
            );
        }

        #[test]
        fn extracts_aliases_from_directory() {
            let dir_path = PathBuf::from("./src/test/examples/aliases_dir/");
            let aliases = process_path(dir_path).unwrap();
            assert_eq!(aliases.len(), 5);
            
            // Check that all expected aliases are present regardless of order
            let alias_names: Vec<&str> = aliases.iter().map(|a| a.name.as_str()).collect();
            assert!(alias_names.contains(&"brc"));
            assert!(alias_names.contains(&"brcs"));
            assert!(alias_names.contains(&"ls"));
            assert!(alias_names.contains(&"ll"));
            assert!(alias_names.contains(&"la"));
            
            // Find specific aliases by name to verify content
            let brc_alias = aliases.iter().find(|a| a.name == "brc").unwrap();
            assert_eq!(brc_alias.content, "cat \"$HOME\"/.bashrc");
            
            let brcs_alias = aliases.iter().find(|a| a.name == "brcs").unwrap();
            assert_eq!(brcs_alias.content, "source \"$HOME\"/.bashrc");
            
            let ls_alias = aliases.iter().find(|a| a.name == "ls").unwrap();
            assert_eq!(ls_alias.content, "ls --color=auto");
            
            let ll_alias = aliases.iter().find(|a| a.name == "ll").unwrap();
            assert_eq!(ll_alias.content, "ls -l");
            
            let la_alias = aliases.iter().find(|a| a.name == "la").unwrap();
            assert_eq!(la_alias.content, "ls -A");
        }

        #[test]
        fn keeps_aliases_of_files_with_invalid_utf8() {
            let file_path =
                env::temp_dir().join(format!("nuit-invalid-utf8-{}.sh", std::process::id()));
            fs::write(&file_path, b"# caf\xe9\nalias gs='git status'\n").unwrap();
            let aliases = process_path(file_path.clone()).unwrap();
            fs::remove_file(&file_path).unwrap();

            assert_eq!(aliases.len(), 1);
            assert_eq!(aliases[0].name, "gs");
            assert_eq!(aliases[0].content, "git status");
        }

        #[test]
        fn follows_sourced_files() {
            let aliases = process_path(PathBuf::from("./src/test/examples/nested/main.sh")).unwrap();
            let definitions: Vec<(&str, &str)> = aliases
                .iter()
                .map(|alias| (alias.name.as_str(), alias.content.as_str()))
                .collect();

            assert_eq!(
                definitions,
                [
                    ("kept", "echo top level"),
                    ("sourced", "echo sourced"),
                    ("from_function", "echo function"),
                    ("last", "echo last"),
                ]
            );
        }

        #[test]
        fn sourced_files_use_the_dialect_of_the_sourcing_file() {
            let aliases = process_path(PathBuf::from("./src/test/examples/config.fish")).unwrap();
            let sourced = aliases.iter().find(|alias| alias.name == "ll").unwrap();

            assert_eq!(sourced.dialect, Dialect::Fish);
            assert!(aliases.iter().any(|alias| alias.name == "gco"));
        }

        #[test]
        fn zsh_suffix_aliases_do_not_hide_regular_ones() {
            let aliases = process_path(PathBuf::from("./src/test/examples/.zshrc")).unwrap();
            let conversions = convert_aliases(&aliases);
            let md: Vec<bool> = conversions
                .iter()
                .filter(|(alias, _)| alias.name == "md")
                .map(|(_, conversion)| matches!(conversion, Conversion::Converted { .. }))
                .collect();

            assert_eq!(md, [false, true]);
        }

        #[test]
        fn resolves_static_source_paths() {
            let home = PathBuf::from(env::var_os("HOME").unwrap());
            let resolve = |argument| resolve_source_path(argument, Path::new("/dir/file.sh"), Dialect::Bash);

            assert_eq!(resolve("~/a.sh"), Some(home.join("a.sh")));
            assert_eq!(resolve("\"$HOME\"/a.sh"), Some(home.join("a.sh")));
            assert_eq!(resolve("\"${HOME}/a.sh\""), Some(home.join("a.sh")));
            assert_eq!(resolve("./a.sh"), Some(PathBuf::from("/dir/./a.sh")));
            assert_eq!(resolve("/a.sh"), Some(PathBuf::from("/a.sh")));
            assert_eq!(resolve("$HOMEBREW/a.sh"), None);
            assert_eq!(resolve("$(which a.sh)"), None);
            assert_eq!(resolve("<(a completion)"), None);
        }

        #[test]
        fn validates_file_paths() {
            let valid_file_path_profile = PathBuf::from("/etc/profile");
            let valid_file_path_bashrc = PathBuf::from("~/.bashrc");
            let invalid_file_path = PathBuf::from("/etc/hosts");

            assert!(validate_file_path(&valid_file_path_profile));
            assert!(validate_file_path(&valid_file_path_bashrc));
            assert!(!validate_file_path(&invalid_file_path));
        }
    }

    mod should_fail {
        use super::super::*;

        #[test]
        fn unreadable_input() {
            assert!(process_path(PathBuf::from("./src/test/examples/missing.sh")).is_err());
        }

        #[test]
        fn unknown_flags() {
            let file_path = PathBuf::from("./src/test/examples/.bash_aliases");
            let aliases = process_path(file_path).unwrap();
            assert_eq!(aliases[0].name, "ls");
            assert_eq!(aliases[0].content, "ls --color=auto");
            assert!(!aliases[0].is_valid_nushell);
            assert_eq!(
                aliases[0].error_messages[0],
                "The `ls` command doesn't have flag `color`."
            );
            assert_eq!(aliases[3].name, "la");
            assert_eq!(aliases[3].content, "ls -A");
            assert!(!aliases[3].is_valid_nushell);
            assert_eq!(
                aliases[3].error_messages[0],
                "The `ls` command doesn't have flag `-A`."
            );
        }

        #[test]
        fn undefined_variables() {
            let file_path = PathBuf::from("./src/test/examples/.bash_aliases");
            let aliases = process_path(file_path).unwrap();
            assert_eq!(aliases[5].name, "invalid_nushell_alias");
            assert_eq!(aliases[5].content, "echo $HOME");
            assert!(!aliases[5].is_valid_nushell);
            assert_eq!(aliases[5].error_messages[0], "Variable not found.");
        }

        #[test]
        fn alias_to_parser_keyword() {
            let file_path = PathBuf::from("./src/test/examples/.bash_aliases");
            let aliases = process_path(file_path).unwrap();
            assert_eq!(aliases[6].name, "node15");
            assert_eq!(aliases[6].content, "source /usr/share/nvm/init-nvm.sh");
            assert!(!aliases[6].is_valid_nushell);
            assert_eq!(
                aliases[6].error_messages[0],
                "Can't create alias to parser keyword."
            );
        }
    }
}
