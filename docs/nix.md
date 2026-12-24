Install with Nix. Needs flakes.

Try it without installing:

```
nix run github:marcelmanz/nu-alias-converter -- ~/.bash_aliases
```

Install it into your profile:

```
nix profile install github:marcelmanz/nu-alias-converter
```

From a checkout, use `.` instead of the URL.

Or add the flake as an input and use its package:

```nix
inputs.nu-alias-converter.url = "github:marcelmanz/nu-alias-converter";
```

```nix
home.packages = [
  inputs.nu-alias-converter.packages.${pkgs.system}.default
];
```
