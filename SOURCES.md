# Sources: Nested aliases and zsh/fish support

| Source | What it gives us |
| ------ | ---------------- |
| `src/syntax_tree/alias.rs:9` | `extract_aliases`, reads name and content from an `alias` command |
| `src/syntax_tree/alias.rs:52-88` | `find_aliases`, top-level only loop and the TODO about functions |
| `src/syntax_tree/convert.rs:31` | `parse_bash`, to be replaced by a parser per dialect |
| `src/syntax_tree/convert.rs:39` | `descendants`, tree walk helper |
| `src/syntax_tree/convert.rs:77` | `is_inside_substitution`, ancestor check to reuse when skipping subshells |
| `src/syntax_tree/convert.rs:87` | `expand_aliases`, existing alias-in-alias recursion |
| `src/syntax_tree/convert.rs:223` | `convert_with_bash`, wrapped `def` to generalize to zsh and fish |
| `src/syntax_tree/convert.rs:267` | `convert_alias`, order in which conversions are tried |
| `src/syntax_tree/convert.rs:311` | `convert_aliases`, last definition wins |
| `src/syntax_tree/quoting.rs:23` | `remove_bash_quotes`, model for the fish version |
| `src/syntax_tree/nushell.rs:52` | `validate_nushell_statement`, check every generated statement goes through |
| `src/syntax_tree/process_file.rs:14` | `validate_file_path`, files accepted in directory mode |
| `src/syntax_tree/process_file.rs:57-116` | `process_file`, `process_dir` and `process_path`, where `source` is followed |
| `src/test/examples/.bash_aliases` | Fixture with an alias inside a function, currently not found |
| <https://crates.io/crates/tree-sitter-fish> | Fish grammar 3.6.0, language version 14, needs `tree-sitter` 0.22 or later |
