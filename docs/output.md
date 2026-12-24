Simple commands become native Nushell aliases. If Nushell has its own command
with the same name but not the same flags, the external one is used:

```nushell
alias gs = git status -s
alias la = ^ls -A
```

Anything that needs shell syntax (pipes, `&&`, `;`, `$(...)`, redirections or
`VAR=value` prefixes) runs in the shell it was written for:

```nushell
def --wrapped gtv [...args] { ^bash -c 'git tag | sort -V "$@"' 'gtv' ...$args }
```

That shell must be in your `PATH`. Its configuration is not loaded.

These run in a subshell, so a `cd` inside them does not change your current
directory.

Aliases that can't be converted, or that only change the shell like
`source file.sh`, are commented out with the reason. `--no-comments` leaves them
out.

## Which aliases are found

If an alias is defined more than once, the last definition is kept. `unalias`
removes earlier ones.

Aliases inside conditionals and functions are included. Conditions are not
evaluated, so every branch counts.

Files loaded with `source` or `.` are followed when their path is fixed, like
`~/.bash_aliases` or `$HOME/.bash_aliases`. Use `--debug` to see the skipped
ones.
