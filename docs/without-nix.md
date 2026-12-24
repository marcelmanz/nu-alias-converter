Install it with Cargo. If you don't have Rust, see https://rustup.rs.

```
cargo install --locked nu-alias-converter
```

Run the same command again to update it.

For the latest unreleased version, install it from the repo:

```
cargo install --locked --git https://github.com/marcelmanz/nu-alias-converter
```

From a checkout, use `--path .` instead of `--git` and the URL.

The command is `nuit`. Make sure `~/.cargo/bin` is in your `PATH`.

For bash completion, add this to `~/.bashrc`:

```
source <(nuit completions bash)
```

For fish, add this to `~/.config/fish/config.fish`:

```
nuit completions fish | source
```

For Nushell, see [nushell.md](nushell.md).
