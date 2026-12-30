# cargo-san

Run cargo commands with a sanitizer. Adds subcommands for [AddressSanitizer](https://clang.llvm.org/docs/AddressSanitizer.html) (`cargo asan`), [HWAddressSanitizer](https://clang.llvm.org/docs/HardwareAssistedAddressSanitizerDesign.html) (`cargo hwasan`), [LeakSanitizer](https://clang.llvm.org/docs/LeakSanitizer.html) (`cargo lsan`) and [ThreadSanitizer](https://clang.llvm.org/docs/ThreadSanitizer.html) (`cargo tsan`).

What is available depends on the target: `cargo lsan` only works on Linux, and `cargo hwasan` mainly on AArch64 Linux and Android.

Install with `cargo install cargo-san` and use with e.g. `cargo asan r`. If the current toolchain is not nightly, it will use `+nightly` automatically.

`cargo hwasan` and `cargo tsan` rebuild std with the sanitizer, which needs the `rust-src` component (`rustup component add rust-src --toolchain nightly`). For better coverage with `cargo asan`, add `-Zbuild-std` to do the same.

For shell completion of all four, add one of these lines to your shell's startup file:

- bash (`~/.bashrc`): `eval "$(cargo asan --completions bash)"`
- zsh (`~/.zshrc`): `eval "$(cargo asan --completions zsh)"`
