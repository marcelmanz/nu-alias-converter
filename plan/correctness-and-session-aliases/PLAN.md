# Plan: Correctness fixes and session-changing aliases

## Goal

Make the generated file always load and always do what the original alias did,
then release that as 0.3.0.

After that, convert what is lost today: aliases that change the session, shell
functions, and aliases that only exist in a running shell.

Each phase ships separately. The existing design stays: native Nushell first,
the original shell as the fallback, every statement checked with `nu-parser`.

---

## Current behaviour

Checked with sample files and Nushell 0.117:

| Input | Today |
| ----- | ----- |
| `ls -lh`, `du -h` | Prints the Nushell help |
| `ls -lt` | `-t` means threads, the list is not sorted by time |
| `sort -n` | Nushell `sort`, rejects piped text |
| `kill -9` | Nushell `kill`, fails with an error |
| `alias sort='ls'` and `alias x='sort --natural'` | The whole file fails to load |
| Input that is unreadable or not UTF-8 | Empty output, exit code 0 |
| `/dev/stdin` as input | Empty output, exit code 0 |
| Output path that can't be written | Panic |
| Second input path | Ignored silently |
| `--output=file` | Rejected as an invalid flag |
| `cd ~/x && ls` | Runs, but the directory change is lost |
| `export A=1`, `source venv/bin/activate` | Commented out |
| `mkcd() { ... }` | Ignored, aliases that use it call a missing command |

---

## Phase 1: correctness, for 0.3.0

### Builtins with other flags

The parser accepts a flag that exists in Nushell even when it means something
else. Passing the parser is not enough.

A simple command that uses a Nushell builtin stays native only when all its
flags are known to match. Otherwise it calls the external with `^`.

| Builtin | Flags kept native |
| ------- | ----------------- |
| `ls` | `-a`, `-l` |
| `rm` | `-f`, `-i`, `-r`, `-v` |
| `cp` | `-f`, `-i`, `-n`, `-r`, `-u`, `-v` |
| `mv` | `-f`, `-i`, `-n`, `-u`, `-v` |
| `mkdir` | `-v` |
| any other | none |

Grouped flags such as `-la` are checked letter by letter. `cp -a` and `cp -p`
are left out on purpose: they mean hidden files and progress in Nushell.

`date`, `find`, `join`, `sort`, `split` and `uniq` always call the external,
even without flags.

The rule only applies to Nushell's own commands. A name that is also an alias in
the same file keeps pointing to that alias.

### Validate the whole file

Each statement is still checked alone. The complete output is then parsed once,
after `.aliasignore` is applied.

If it fails, the statement at the error position moves to its next candidate, or
is commented out, and the output is parsed again. The happy path stays at one
extra parse.

### Never lose the previous output

- Failing to read the input is an error with a non-zero exit code. A sourced
  file that can't be read is still skipped.
- In directory mode, an unreadable file is reported and skipped. It only fails
  when no file could be read.
- Read bytes and convert invalid UTF-8 lossily, so one bad byte in a comment
  does not lose every alias.
- Write to a temporary file next to the output, then rename it.
- Resolve symlinks first, so a linked output file is not replaced by a regular
  one.

### Command line

Keep the flag table in `src/command/flags.rs`, which also generates the help,
completions and man page. No argument parser dependency.

- Accept `--output=file`.
- Reject a second path and unknown flags with exit code 1, on stderr.
- Print a summary such as `42 converted, 3 failed, 2 ignored`.

### Simplify

- Remove `printer.rs`, `traverser.rs` and the commented-out code.
- Remove `GatheredArgs`, which only exists to be copied into `CliArgs`.
- Remove `is_valid_nushell`, `error_messages` and `validate_aliases`. The
  conversion asks for the parser errors only when everything else failed.
- Read debug mode only through `is_debug_mode()`.

---

## Phase 2: session-changing aliases

A generated `nuit-session` command runs the script in its shell, then copies the
final directory and environment into Nushell:

```nushell
def --env --wrapped proj [...args] {
  nuit-session bash 'cd ~/projects && ls "$@"' 'proj' ...$args
}
```

The helper is written to the output only when an alias needs it. It works like
this, checked with a prototype in bash and zsh:

- An `EXIT` trap runs `env -0` into a temporary file. For fish, a function on
  the `fish_exit` event does the same.
- Changed variables go through `load-env`, then `cd` moves to the final `PWD`.
- `PATH` is split into a list, so `source venv/bin/activate` works.
- `PWD`, `OLDPWD`, `SHLVL`, `_` and exported functions are never copied.
- State is copied even when the script fails, and `LAST_EXIT_CODE` is set.

Used only when the script runs `cd`, `pushd`, `popd`, `export`, `unset`,
`source` or `.` outside a subshell. Fish also uses `set -x`. Other aliases keep
the current `def`, because this one has limits:

- The output goes to the terminal, it can't be piped in Nushell.
- `exec` skips the trap, so the session stays unchanged.
- Shell functions and unexported variables are lost. After activating a
  virtualenv, `deactivate` does not exist.

A plain `cd path` stays a native alias. `alias`, `set`, `shopt`, `unalias` and
`umask` alone stay commented out, they have no effect outside the shell.

---

## Phase 3: functions

Functions defined at the top level or in a condition become commands that carry
their own source:

```nushell
def --wrapped greet [...args] {
  ^bash -c 'greet() { echo "hi $1"; }
greet "$@"' 'greet' ...$args
}
```

- Functions it calls are included too, found with `used_commands`.
- An alias that uses a function includes it the same way.
- Functions that change the session, like `mkcd`, use `nuit-session`.
- Names starting with `_`, and names of Nushell commands, are skipped.
- `.aliasignore` applies to functions as well.
- The last definition of a name wins, across aliases and functions.

---

## Phase 4: aliases from a running shell

`nuit --from bash|zsh|fish` asks the shell for its aliases instead of reading
files. It finds the ones from oh-my-zsh, plugins and conditions.

| Shell | Command |
| ----- | ------- |
| bash | `bash -ic 'echo MARKER; alias'` |
| zsh | `zsh -ic 'echo MARKER; alias -L'` |
| fish | `fish -ic 'echo MARKER; alias; abbr --show'` |

- Everything before the marker is dropped, since startup files print text.
- The rest goes through the existing extraction for that dialect.
- A missing marker is an error and keeps the previous output. This happens when
  a startup file runs `exec nu`, checked with bash.
- `NUIT_RUNNING` is set for the shell, and `nuit` exits early when it finds it.
  Without it, `exec nu` in `.bashrc` and `nuit` in `env.nu` loop forever.
- Stdin is closed and the shell is stopped after 10 seconds.
- `--from` and a path can't be combined.

This runs the user's startup files, so it stays opt-in.

---

## Phase 5: small additions

- Document writing to `$nu.user-autoload-dirs`, so `config.nu` needs no edits.
- Convert fish `abbr` to `$env.config.abbreviations`, which Nushell 0.117 has.

---

## Files to create / modify

1. `src/syntax_tree/builtins.rs` NEW
   - `MATCHING_FLAGS`, the table above
   - `ALWAYS_EXTERNAL`, the names above
   - `fn behaves_like_external(command: &str, arguments: &[String]) -> bool`

2. `src/syntax_tree/convert.rs` MODIFY
   - `convert_alias` returns its ordered candidates, using `builtins`
   - `convert_with_shell` picks `nuit-session` for scripts that change state
   - Expand functions next to aliases

3. `src/syntax_tree/nushell.rs` MODIFY
   - `validate_file`, returning the position of the first error

4. `src/output/writer.rs` MODIFY
   - Apply `.aliasignore` before choosing candidates
   - Whole file validation, temporary file and rename, summary
   - Write the session helper when needed

5. `src/output/session.nu` NEW
   - The `nuit-session` helper, loaded with `include_str!`

6. `src/syntax_tree/process_file.rs` MODIFY
   - `process_path` returns a `Result`
   - Lossy reading and function definitions

7. `src/syntax_tree/alias.rs`, `src/syntax_tree/fish.rs` MODIFY
   - `DefinitionKind::Function`
   - Remove the early validation

8. `src/syntax_tree/live_shell.rs` NEW
   - `fn read_aliases(dialect: Dialect) -> Result<String, String>`

9. `src/command/arguments.rs`, `src/command/flags.rs`, `src/main.rs` MODIFY
   - Command line fixes, then the `--from` flag

10. `src/syntax_tree/printer.rs`, `src/syntax_tree/traverser.rs` DELETE

11. `tests/load.rs` NEW
    - Runs `nuit` on the fixtures and loads the output in a real `nu`

12. `.github/workflows/rust.yml`, `flake.nix` MODIFY
    - Clippy with warnings denied
    - `nushell`, `zsh` and `fish` for the load tests

13. `docs/`, `completions/`, `man/` MODIFY
    - Updated with each phase, generated files with `just completions`

---

## Order of work

1. Commit the pending completions and license changes first, since phase 1
   touches the same files.
2. Remove dead code and fix clippy, with no change in output.
3. Load tests in a real Nushell, starting with the failing cases above.
4. Safe reading and writing.
5. Builtin flags, then whole file validation.
6. Command line fixes and the summary.
7. Release 0.3.0.
8. Phases 2 to 5 in order. Functions need the session helper.

Compare the output for a real `~/.bash_aliases` before and after each step. It
should not change unless the step is meant to change it.

---

## Open questions / assumptions

- Decided: `ls -lh` calls the external and prints text. Flags are never dropped
  to keep a command native, so an alias always does what the original did.
- An alias named after a builtin, like `ls='ls -lh'`, stays commented out, since
  replacing `ls` with the external would break scripts that expect a table.
- Variables removed by the script are not removed in Nushell yet. The prototype
  only adds and changes them.
- `env -0` is assumed to exist on macOS, to be checked.
- Not planned: more shells and zsh global aliases, a lot of work for few users.
