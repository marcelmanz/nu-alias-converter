List the aliases you don't want in Nushell in a `.aliasignore` file, one per
line. Start a line with `!` to ignore every alias that uses a command:

```gitignore
# ~/.aliasignore
la
gst
!htop
```

This ignores the aliases `la` and `gst`, and all the aliases that use `htop`.

The first file found is used, looking in:

1. the current directory
2. your home directory
3. the Nushell config directory, `$XDG_CONFIG_HOME/nushell` or
   `~/.config/nushell`

Ignored aliases are kept as comments, `--no-comments` leaves them out.
