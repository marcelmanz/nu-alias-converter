mod command;
mod config;
mod output;
mod syntax_tree;

use command::{
    arguments::CliArgs,
    completions::{self, COMPLETIONS_USAGE},
};
use config::alias_ignore::{self, AliasIgnoreResult};
use output::writer::process_and_write_aliases;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};
use syntax_tree::process_file::process_path;

fn exit_with_completions_usage() {
    eprintln!("{COMPLETIONS_USAGE}");
    std::process::exit(1);
}

fn print_completions(arguments: &[String]) {
    match arguments {
        [flag] if flag == "-h" || flag == "--help" => println!("{COMPLETIONS_USAGE}"),
        [shell] => match completions::script(shell) {
            Some(script) => print!("{script}"),
            None => exit_with_completions_usage(),
        },
        _ => exit_with_completions_usage(),
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let Some((command, rest)) = arguments.split_first() {
        if command == "completions" {
            return print_completions(rest);
        }
    }

    let args = CliArgs::new().unwrap_or_else(|e| {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    });
    let file_path = PathBuf::from(&args.file_path);

    if !Path::new(&args.file_path).exists() {
        eprintln!("Error: File path {} does not exist", args.file_path);
        std::process::exit(1);
    }

    let alias_ignore_result = alias_ignore::get_ignore_set().unwrap_or_else(|| AliasIgnoreResult {
        alias_ignores:   HashSet::new(),
        command_ignores: Vec::new(),
    });

    let aliases = process_path(file_path).unwrap_or_else(|e| {
        eprintln!("Error: Could not read {}: {}", args.file_path, e);
        std::process::exit(1);
    });
    if let Err(e) = process_and_write_aliases(aliases, alias_ignore_result, &args) {
        eprintln!("Error: Could not write {}: {}", args.output_path, e);
        std::process::exit(1);
    }
}
