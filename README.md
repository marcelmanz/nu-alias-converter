**nu-alias-converter**

convert your bash, zsh and fish aliases to Nushell, without breaking your
config.

Nushell can't source `~/.bash_aliases`. `nuit` reads it and writes a file that
Nushell can, so you keep one alias file for every shell.

Every alias is checked with Nushell's own parser. The ones that can't be
converted are commented out with the reason.

Try it with Nix:

```
nix run github:marcelmanz/nu-alias-converter -- ~/.bash_aliases
```

Install it with Cargo:

```
cargo install --locked nu-alias-converter
```

More in [docs/without-nix.md][0], or with Nix in [docs/nix.md][1].

Convert a file, into `bash-aliases.nu` in the current directory:

```
nuit ~/.bash_aliases
```

To keep Nushell in sync with your aliases, see [docs/nushell.md][2].

Docs:

- [docs/usage.md][3]: files, directories and options
- [docs/nushell.md][2]: load the aliases in every Nushell session
- [docs/output.md][4]: what gets generated
- [docs/aliasignore.md][5]: skip aliases
- [docs/shells.md][6]: bash, zsh and fish support
- [docs/release.md][7]: cutting a release

Plans are in [plan/][8].

License: see [LICENSE.md][9].

[0]: docs/without-nix.md
[1]: docs/nix.md
[2]: docs/nushell.md
[3]: docs/usage.md
[4]: docs/output.md
[5]: docs/aliasignore.md
[6]: docs/shells.md
[7]: docs/release.md
[8]: https://github.com/marcelmanz/nu-alias-converter/tree/main/plan
[9]: LICENSE.md
