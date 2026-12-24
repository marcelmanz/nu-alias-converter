# Plan: Nested aliases and zsh/fish support

## Goal

Finish the two open items in `TODO.md`: find aliases wherever they are defined
in a script, and convert zsh and fish files correctly.

Both reuse the existing pipeline. Extraction produces `Alias` values, and
`convert_aliases` turns each one into a single validated Nushell statement.

Phase 1 (nested aliases) and phase 2 (zsh and fish) can ship separately.

---

## Current behaviour

Checked against 0.2.0 with sample files:

| Input | Today |
| ----- | ----- |
| Alias inside `if`, `&&` or a function | Dropped silently |
| Alias in a file loaded with `source` or `.` | Dropped silently |
| `unalias x` | Ignored, `x` is still generated |
| zsh `alias -g G='\| grep'` | Commented out with an unrelated error |
| zsh `alias -s md=nvim` | Wrong: becomes an `md` command |
| zsh `alias -r x='git x'` | Works |
| fish file | No aliases found at all in the sample |

Aliases that use other aliases are already resolved recursively since 0.2.0.

`shopt -s expand_aliases` needs no code. It controls whether a script expands
aliases, not which ones it defines, and interactive bash always has it on.

---

## Phase 1: nested aliases

- Walk the whole tree in document order instead of only the top level.
- Skip command substitutions and subshells: aliases there never reach the
  user's shell.
- Conditions are not evaluated. Every branch is included and the last
  definition wins, as for repeated aliases today.
- An alias defined in a function never replaces one that already exists, since
  bash only defines it once the function runs.
- `unalias name` removes earlier definitions, `unalias -a` removes all of them.
  It only applies where it always runs, not inside a condition or function.
- `source` and `.` are followed in place, so definition order is kept.
- Only static paths are followed: literals, `~`, `$HOME` and `${HOME}`. Others
  are skipped and reported with `--debug`.
- Relative paths resolve against the directory of the file being read.
- Canonical paths of files being read are tracked, so cycles end.

---

## Phase 2: zsh and fish

### Dialect detection

First match wins: file extension, known file name (`.zshrc`, `config.fish`),
shebang, then bash as the default.

A sourced file is read as the shell that sources it. For example, fish reads a
`~/.bash_aliases` loaded from `config.fish` as fish code.

### zsh

The bash grammar is kept. Only the `alias` options differ:

| Option | Result |
| ------ | ------ |
| `-r` | Regular alias |
| `-g` | Commented out, Nushell has no global aliases |
| `-s` | Commented out, Nushell has no suffix aliases |

Bodies that need a shell run with `zsh -fc '...' name ...$args`, since zsh-only
syntax fails in bash.

A zsh or fish body that the grammar rejects is still run in its own shell, since
the grammars miss valid syntax such as `HEAD^` in fish.

### fish

Uses the `tree-sitter-fish` grammar. Forms to extract:

```fish
alias one 'git one'
alias two='git two'
alias -s three 'git three'
abbr -a four git four
```

Fish quoting differs from bash: inside single quotes, `\'` and `\\` are escapes.

Bodies that need fish run like this. `$argv` receives the arguments, checked
with fish directly:

```nushell
def --wrapped x [...args] { ^fish --no-config -c 'git a; and git b $argv' -- ...$args }
```

---

## Files to create / modify

1. `src/syntax_tree/dialect.rs` NEW
   - `enum Dialect { Bash, Zsh, Fish }`
   - `Dialect::detect(path, code)`
   - `parse(code)` with the grammar for each dialect, replacing `parse_bash`

2. `src/syntax_tree/alias.rs` MODIFY
   - `Alias` gets `dialect: Dialect` and `unsupported: Option<String>`
   - `find_aliases` becomes a recursive walk returning
     `Vec<Definition>`: `Alias`, `Unalias` or `Source`
   - `extract_aliases` handles the zsh options

3. `src/syntax_tree/fish.rs` NEW
   - Extraction of `alias` and `abbr`
   - Removal of fish quotes

4. `src/syntax_tree/process_file.rs` MODIFY
   - Apply `Unalias` and follow `Source`, tracking files being read
   - `validate_file_path` accepts `.fish` files

5. `src/syntax_tree/convert.rs` MODIFY
   - `convert_with_bash` becomes `convert_with_shell`, taking the dialect
   - `convert_alias` returns `Failed` for unsupported aliases
   - Only expand aliases into others of the same dialect

6. `src/syntax_tree/mod.rs`, `Cargo.toml` MODIFY
   - Register the modules, add `tree-sitter-fish`

7. `src/test/examples/` NEW fixtures
   - `nested/` with a sourced file and a cycle, `.zshrc`, `config.fish`

8. `README.md`, `CHANGELOG.md` MODIFY
   - Shell support table, sourced files, needed shells in `PATH`

---

## Order of work

1. Recursive walk, with the existing fixtures passing.
2. `unalias`, then `source` with cycle protection.
3. Release phase 1.
4. `Dialect` with bash only, so the refactor changes no output.
5. zsh options and `zsh -fc`.
6. `tree-sitter-fish`: check that it builds next to `tree-sitter` 0.24 first.
7. Fish extraction and conversion.
8. Docs and release phase 2.

Compare the output for a real `~/.bash_aliases` before and after each step. It
should not change unless the step is meant to change it.

---

## Open questions / assumptions

- Decided: aliases inside functions are included. They only exist in bash once
  the function runs, so some may be unexpected.
- For `if`/`else` with the same alias in both branches, the `else` one wins.
- Decided: `source` is always followed, so the result matches what the user has
  in bash. Unwanted aliases go in `.aliasignore`; no flag until one is needed.
- Bash resolves relative `source` paths from the working directory. Using the
  file's directory is an assumption that fits config files better.
- fish `abbr` is treated as an alias. `--function`, `--regex` and
  `--position anywhere` have no equivalent and are commented out.
- fish `function` definitions are out of scope.
