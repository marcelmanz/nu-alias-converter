Convert a file:

```
nuit ~/.bash_aliases
```

This writes `bash-aliases.nu` in the current directory, replacing it if it
exists. If the input can't be read, the existing file is kept.

Choose another path with `-o`:

```
nuit ~/.bash_aliases -o ~/aliases.nu
```

Convert the shell files of a directory into one file:

```
nuit /path/to/directory
```

Subdirectories are not read. These files are:

- `*.sh`, `*.bash`, `*.zsh`, `*.fish` and `*.env`
- names starting with `.bash` or `.zsh`, except the history files
- `.profile`, `.aliases` and `.shellrc`

Options:

| Option                 | Does                                         |
| ---------------------- | -------------------------------------------- |
| `-o`, `--output`       | path of the generated file                   |
| `-nc`, `--no-comments` | leave out the failed aliases and other notes |
| `-d`, `--debug`        | print what is read, ignored and skipped      |
| `-h`, `--help`         | print the help                               |
| `-v`, `--version`      | print the version                            |

`nuit completions` prints the completion for bash, fish or Nushell. To convert a
directory with that name, use `nuit ./completions`.

To load the result in Nushell, see [nushell.md](nushell.md).
