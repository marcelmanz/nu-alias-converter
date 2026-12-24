const MATCHING_FLAGS: [(&str, &str); 6] = [
    ("cp", "finruv"),
    ("history", "c"),
    ("ls", "al"),
    ("mkdir", "v"),
    ("mv", "finuv"),
    ("rm", "firv"),
];

const ALWAYS_EXTERNAL: [&str; 6] = ["date", "find", "join", "sort", "split", "uniq"];

/// Whether a Nushell builtin does the same as the external command of that name.
pub fn behaves_like_external(command: &str, arguments: &[String]) -> bool {
    let flags_belong_to_another_command = command == "exec";
    if flags_belong_to_another_command {
        return true;
    }
    if ALWAYS_EXTERNAL.contains(&command) {
        return false;
    }

    let matching_flags = MATCHING_FLAGS
        .iter()
        .find(|(name, _)| *name == command)
        .map_or("", |(_, flags)| flags);

    arguments
        .iter()
        .map(|argument| argument.trim_start_matches(['$', '\'', '"', '`']))
        .filter_map(|argument| argument.strip_prefix('-'))
        .filter(|flags| !flags.is_empty())
        .all(|flags| flags.chars().all(|flag| matching_flags.contains(flag)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn behaves(command: &str) -> bool {
        let mut words = command.split(' ').map(str::to_string);
        let name = words.next().unwrap();
        behaves_like_external(&name, &words.collect::<Vec<_>>())
    }

    #[test]
    fn matching_flags_stay_native() {
        for command in [
            "ls",
            "ls -la",
            "rm -rf x",
            "cp -r a b",
            "cd -",
            "exec zsh -l",
        ] {
            assert!(behaves(command), "{command}");
        }
    }

    #[test]
    fn other_flags_need_the_external() {
        for command in [
            "ls -lt",
            "ls --all",
            "cp -a a b",
            "du -h",
            "kill -9",
            "kill '-9'",
            "sort",
            "date",
        ] {
            assert!(!behaves(command), "{command}");
        }
    }
}
