# TODO

**Phase 1: correctness, for 0.3.0**

- [ ] Remove dead code with no change in output
  - [ ] Delete the printer and traverser modules
  - [ ] Delete commented-out code
  - [ ] Merge the gathered arguments struct into the final one
  - [ ] Drop the early validation pass and its two alias fields
  - [ ] Read debug mode through one function
  - [ ] Fix the clippy error and warnings

- [ ] Test the output in a real Nushell
  - [ ] Add an integration test that converts a fixture and loads it
  - [ ] Add nushell, zsh and fish to the flake and the CI job
  - [ ] Run clippy in CI with warnings denied
  - [ ] Add the failing cases from the plan as fixtures

- [x] Never lose the previous output
  - [x] Fail with an error when the input can't be read
  - [x] Report and skip unreadable files in directory mode
  - [x] Read files that are not valid UTF-8
  - [x] Write to a temporary file, then rename it
  - [x] Keep a symlinked output file as a symlink
  - [x] Show an error instead of a panic when the output can't be written

- [x] Call the external when a builtin does not behave the same
  - [x] Add the table of flags that match
  - [x] Check grouped flags letter by letter
  - [x] Always use the external for date, find, join, sort, split and uniq
  - [x] Keep names that are aliases in the same file

- [ ] Validate the whole output file
  - [ ] Apply the ignore file before choosing statements
  - [ ] Parse the complete output once
  - [ ] On failure, try the next candidate or comment the alias out

- [ ] Fix the command line
  - [ ] Accept output with an equals sign
  - [ ] Reject a second path
  - [ ] Print errors to stderr
  - [ ] Print how many aliases were converted, failed and ignored

- [ ] Update the docs and release 0.3.0

**Phase 2: session-changing aliases**

- [ ] Write the session helper
  - [ ] Copy the directory and changed variables from bash and zsh
  - [ ] Support fish with its exit event
  - [ ] Convert PATH to a list
  - [ ] Copy the state and set the exit code when the script fails
  - [ ] Remove the temporary file in every case

- [ ] Use the helper only for scripts that change the session
  - [ ] Detect cd, pushd, popd, export, unset and source outside subshells
  - [ ] Detect exported variables in fish
  - [ ] Write the helper to the output only when it is used
  - [ ] Drop the note about directory changes that do not persist

- [ ] Test directory, variables, PATH and a failing script in Nushell
- [ ] Check that env supports null separators on macOS
- [ ] Document the limits: no pipes, exec and lost functions

**Phase 3: functions**

- [ ] Extract function definitions in bash, zsh and fish
- [ ] Convert a function to a command that carries its source
  - [ ] Include the functions it calls
  - [ ] Use the session helper when it changes the session
- [ ] Include functions used by aliases
- [ ] Skip private names and names of Nushell commands
- [ ] Apply the ignore file to functions
- [ ] Let the last definition win across aliases and functions
- [ ] Document function support

**Phase 4: aliases from a running shell**

- [ ] Add the from flag for bash, zsh and fish
  - [ ] Reject it together with a path
  - [ ] Regenerate completions and the man page
- [ ] Read the aliases from an interactive shell
  - [ ] Drop everything before the marker
  - [ ] Fail when the marker is missing
  - [ ] Close stdin and stop after 10 seconds
- [ ] Exit early when nuit is started by its own shell
- [ ] Test startup files that print text, hang and start Nushell
- [ ] Document that it runs the startup files

**Phase 5: small additions**

- [ ] Document the autoload directory instead of editing the config
- [ ] Convert simple fish abbreviations to Nushell ones
