| Shell        | Support                               |
| ------------ | ------------------------------------- |
| `sh`, `bash` | full                                  |
| `zsh`        | no global or suffix aliases           |
| `fish`       | `alias` and simple `abbr` definitions |

The shell is detected from the file extension, the file name or the `#!` line,
and defaults to bash. Sourced files are read as the shell that sources them.

## zsh

Global (`-g`) and suffix (`-s`) aliases have no Nushell equivalent, so they are
commented out.

## fish

`abbr` is converted like `alias`. Abbreviations with `--regex`, `--function`,
`--command`, `--set-cursor` or `--position anywhere` are commented out.
