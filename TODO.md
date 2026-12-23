# TODO:

**Parsing Bash Aliases**

- [x] Use tree-sitter to parse Bash and get all aliases
- [x] Resolve aliases that use other aliases
- [x] Find aliases that are not at the top level
  - [x] Walk the whole tree in document order
  - [x] Include aliases inside conditionals, lists and functions
  - [x] Skip subshells and command substitutions
  - [x] Update the test that expects the alias in a function to be missing
- [x] Apply unalias, for one name and for all of them
- [x] Follow files loaded with source or a dot
  - [x] Resolve literal, tilde and HOME paths
  - [x] Resolve relative paths from the directory of the current file
  - [x] Stop on cycles
  - [x] Report skipped dynamic paths in debug mode
  - [x] Add fixtures with a sourced file and a cycle

**Conversion to Nushell Format**

- [x] Convert aliases to Nushell format
- [x] Validate alias content to ensure it is valid Nushell (with nu-parser)

**File Handling**

- [x] Write the converted aliases to a file
  - [x] Write once
  - [x] Use Nushell `env.nu`
- [x] Handle multiple files in a directory
- [ ] Handle non-Bash script files (zsh, fish)
  - [ ] Add a dialect type with bash, zsh and fish
    - [ ] Detect it from extension, file name, then shebang
    - [ ] Store it in each alias
    - [ ] Only expand aliases into others of the same dialect
  - [ ] Support zsh
    - [ ] Keep regular aliases and comment out global and suffix ones
    - [ ] Run bodies that need a shell in zsh
    - [ ] Add a zshrc fixture
  - [ ] Support fish
    - [ ] Check that the fish grammar builds with the current tree-sitter
    - [ ] Extract alias in its space, equals and save forms
    - [ ] Extract simple abbr definitions and comment out the rest
    - [ ] Remove fish quotes
    - [ ] Run bodies that need a shell in fish
    - [ ] Accept fish files in directory mode
    - [ ] Add a config.fish fixture
  - [ ] Update the shell support table in the README
- [x] Add `.alias_ignore` file to skip certain aliases during conversion
  - [x] Ignore aliases by name
  - [x] Ignore aliases by command
  - [x] Check for .alias_ignore in the current directory
  - [x] Check for .alias_ignore in nu config directory
- [x] Handle cases when no aliases are found in the file
- [x] Handle empty files

**Flags and Modes**

- [x] Add `--help` flag
- [x] Add `--no-comments` flag
- [x] Handle `*.nu` files error
- [x] Add `--output` flag to specify the output file path and name
- [x] Handle missing files
- [x] Add debug mode

**Performance**

- [x] Use rayon to parallelize the conversion process
  - Improved from 25 seconds to 5 seconds with a 28888 line aliases file ✅
