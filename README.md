# cargo-asan

Run cargo commands with [AddressSanitizer](https://clang.llvm.org/docs/AddressSanitizer.html).
Install with `cargo install cargo-asan2` and use with `cargo asan r`. If the current toolchain is not nightly, it will use `+nightly` automatically.

For better coverage, add `-Zbuild-std`.

For bash completion, add `eval "$(cargo asan --completions bash)"` to your `~/.bashrc`.
