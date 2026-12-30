# cargo-asan

Run cargo commands with [AddressSanitizer](https://clang.llvm.org/docs/AddressSanitizer.html).
Install with `cargo install cargo-asan2` and use with `cargo asan r`. If the current toolchain is not nightly, it will use `+nightly` automatically.

For better coverage, add `-Zbuild-std`.

For shell completion, add one of these lines to your shell's startup file. Both build on cargo's own completion, so that has to be set up too (with oh-my-zsh, enable the `rust` plugin).

- bash (`~/.bashrc`): `eval "$(cargo asan --completions bash)"`
- zsh (`~/.zshrc`): `eval "$(cargo asan --completions zsh)"`
