use std::sync::OnceLock;

use super::flags::{help, Flag};

pub struct CliArgs {
    pub file_path:   String,
    pub output_path: String,
    pub no_comments: bool,
}

struct GatheredArgs {
    file_path:      Option<String>,
    output_path:    String,
    no_comments:    bool,
    arguments:      Vec<String>,
    #[allow(unused)]
    remaining_args: Vec<String>,
}

pub static DEBUG_MODE_GLOBAL: OnceLock<bool> = OnceLock::new();

pub fn is_debug_mode() -> bool {
    *DEBUG_MODE_GLOBAL.get().unwrap_or(&false)
}

pub static DEFAULT_OUTPUT_PATH: &str = "bash-aliases.nu";

impl CliArgs {
    fn gather() -> GatheredArgs {
        let mut arguments: Vec<String> = Vec::new();
        let mut script_name = None;
        let mut args = std::env::args();
        let mut no_comments = false;
        let mut output_path = DEFAULT_OUTPUT_PATH.to_string();

        // Skip the program name
        args.next();

        while let Some(arg) = args.next() {
            if !arg.starts_with('-') && script_name.is_none() {
                if arg.ends_with(".nu") {
                    eprintln!("Error: Invalid script name '{}'.\nThe input should be a bash aliases script, not a Nushell script.", arg);
                    std::process::exit(1);
                }

                script_name = Some(arg);
                // TODO: Check if this should be continue or break
                continue;
            };

            let flag_value = match Flag::find(&arg).map(|flag| flag.long) {
                Some("--no-comments") => {
                    no_comments = true;
                    Some(arg.to_string())
                }
                Some("--debug") => {
                    DEBUG_MODE_GLOBAL.get_or_init(|| true);
                    Some(arg.to_string())
                }
                Some("--output") => {
                    if let Some(value) = args.next() {
                        output_path = value;
                    } else {
                        eprintln!("Error: {} needs a file path", arg);
                        std::process::exit(1);
                    }

                    Some(arg.to_string())
                }
                Some("--version") => {
                    println!("v{}", env!("CARGO_PKG_VERSION"));
                    std::process::exit(0);
                }
                Some("--help") => Some(arg.to_string()),
                _ if arg.starts_with('-') => {
                    println!("Invalid flag: {}", arg);
                    println!("Use -h for help");
                    std::process::exit(1);
                }
                _ => None,
            };

            if let Some(flag_value) = flag_value {
                arguments.push(flag_value);
            }
        }

        GatheredArgs {
            arguments,
            file_path: script_name,
            output_path: output_path.clone().to_string(),
            no_comments,
            remaining_args: args.collect(),
        }
    }

    pub fn new() -> Result<Self, &'static str> {
        let gathered = Self::gather();
        let is_help_request = gathered
            .arguments
            .iter()
            .any(|arg| arg == "--help" || arg == "-h");

        if is_help_request {
            print!("{}", help());
            std::process::exit(0);
        }

        let file_path = gathered
            .file_path
            .ok_or("No file path provided.\nShow the help menu with -h or --help")?;

        Ok(Self {
            file_path,
            output_path: gathered.output_path,
            no_comments: gathered.no_comments,
        })
    }
}
