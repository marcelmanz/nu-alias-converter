Regenerate the aliases at the start of each session, so Nushell always has your
latest ones.

Add this to the end of `env.nu`, `$nu.env-path` prints where it is:

```nushell
nuit ~/.bash_aliases -o $"($nu.default-config-dir)/bash-aliases.nu" | ignore
```

Add this to `config.nu`, `$nu.config-path` prints where it is:

```nushell
source bash-aliases.nu
```

For completions of `nuit` itself, run this once:

```nushell
mkdir $nu.user-autoload-dirs.0
nuit completions nushell | save -f ($nu.user-autoload-dirs.0 | path join nuit.nu)
```

Don't edit the generated file, changes to it are overwritten. To leave aliases
out, see [aliasignore.md](aliasignore.md).
