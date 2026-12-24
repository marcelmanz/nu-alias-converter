pub struct Flag {
    pub short:       &'static str,
    pub long:        &'static str,
    pub value:       Option<&'static str>,
    pub description: &'static str,
}

pub const ABOUT: &str =
    "Converts bash, zsh and fish aliases to Nushell without breaking your config.";

pub const USAGE: &[&str] = &[
    "nuit [options] <path>",
    "nuit completions bash|fish|nushell",
];

pub const PATH_DESCRIPTION: &str = "Alias file to convert, or a directory of them";

pub const COMPLETIONS_DESCRIPTION: &str = "Print the shell completion";

pub const EXAMPLE: &str = "nuit --no-comments ~/.bash_aliases";

pub const FLAGS: &[Flag] = &[
    Flag {
        short:       "-nc",
        long:        "--no-comments",
        value:       None,
        description: "Do not include comments with the failed aliases in the output",
    },
    Flag {
        short:       "-d",
        long:        "--debug",
        value:       None,
        description: "Print debug information during conversion",
    },
    Flag {
        short:       "-h",
        long:        "--help",
        value:       None,
        description: "Display this help message and exit",
    },
    Flag {
        short:       "-o",
        long:        "--output",
        value:       Some("file"),
        description: "Specify the output file path, default bash-aliases.nu",
    },
    Flag {
        short:       "-v",
        long:        "--version",
        value:       None,
        description: "Display the version of the program",
    },
];

impl Flag {
    pub fn find(argument: &str) -> Option<&'static Flag> {
        FLAGS
            .iter()
            .find(|flag| flag.short == argument || flag.long == argument)
    }

    pub fn usage(&self) -> String {
        let names = format!("{:<4} {}", format!("{},", self.short), self.long);
        match self.value {
            Some(value) => format!("{names} <{value}>"),
            None => names,
        }
    }
}

pub fn help() -> String {
    let mut entries: Vec<(String, &str)> = FLAGS
        .iter()
        .map(|flag| (flag.usage(), flag.description))
        .collect();
    let options = entries.len();
    entries.push(("<path>".to_string(), PATH_DESCRIPTION));
    entries.push(("completions".to_string(), COMPLETIONS_DESCRIPTION));

    let width = entries
        .iter()
        .map(|(name, _)| name.len())
        .max()
        .unwrap_or(0);
    let lines: Vec<String> = entries
        .iter()
        .map(|(name, description)| format!("  {name:<width$}  {description}\n"))
        .collect();

    format!(
        "{ABOUT}\n\nUsage: {}\n\nOptions:\n{}\nArguments:\n{}\nCommands:\n{}\nExample:\n  {EXAMPLE}\n",
        USAGE.join("\n       "),
        lines[..options].concat(),
        lines[options],
        lines[options + 1],
    )
}
