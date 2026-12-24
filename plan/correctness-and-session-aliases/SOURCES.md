# Sources: Correctness fixes and session-changing aliases

| Source | What it gives us |
| ------ | ---------------- |
| `src/syntax_tree/convert.rs:13-29` | `SHELL_STATE_COMMANDS` and `SHELL_ONLY_COMMANDS`, starting point to detect session changes |
| `src/syntax_tree/convert.rs:77` | `used_commands`, finds the functions a script calls |
| `src/syntax_tree/convert.rs:94` | `expand_aliases`, recursion to mirror for functions |
| `src/syntax_tree/convert.rs:202` | `convert_simple_command`, where builtin flags are not checked |
| `src/syntax_tree/convert.rs:252` | `convert_with_shell`, generates the `def` and the lost `cd` note |
| `src/syntax_tree/convert.rs:324` | `convert_alias`, ordered candidates, each validated alone |
| `src/syntax_tree/convert.rs:376` | `convert_aliases`, last definition wins |
| `src/syntax_tree/nushell.rs:39` | `is_nushell_command`, tells builtins from externals |
| `src/syntax_tree/nushell.rs:52` | `validate_nushell_statement`, model for the whole file check |
| `src/syntax_tree/alias.rs:76` | `DefinitionKind`, gets the function variant |
| `src/syntax_tree/alias.rs:142` | `collect_definitions`, tree walk that skips over functions |
| `src/syntax_tree/alias.rs:193` | `validate_aliases`, early pass to remove |
| `src/syntax_tree/fish.rs` | Extraction of fish `alias` and `abbr` |
| `src/syntax_tree/process_file.rs:71` | `collect_aliases`, hides read errors unless in debug mode |
| `src/syntax_tree/process_file.rs:182` | `process_dir`, directory mode |
| `src/syntax_tree/dialect.rs:80` | `nushell_call`, how each shell is started |
| `src/syntax_tree/quoting.rs:93` | `quote_for_nushell`, quotes the scripts |
| `src/output/writer.rs:15` | `process_and_write_aliases`, truncates the output and applies `.aliasignore` late |
| `src/command/arguments.rs:29` | `gather`, hand-written argument loop with the clippy error |
| `src/command/flags.rs` | Flag table shared by help, completions and man page |
| `src/command/completions.rs` | Generated files and the test that keeps them current |
| `.github/workflows/rust.yml` | CI, builds and tests only |
| `docs/nushell.md` | Setup that runs `nuit` from `env.nu` at each start |
| `plan/done/nested-aliases-zsh-fish/PLAN.md` | Earlier decisions that still hold |
