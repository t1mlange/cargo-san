# Zsh completion for `cargo asan`, `lsan`, `hwasan` and `tsan`: completes
# `cargo asan <args>` exactly like `cargo <args>`. Cargo's own completion,
# which must be set up, calls `_cargo-<name>` for subcommands it does not know.
#
# Install: echo 'eval "$(cargo asan --completions zsh)"' >> ~/.zshrc

_cargo-asan _cargo-lsan _cargo-hwasan _cargo-tsan() {
    # `words` starts at the subcommand here. Skip our own options after it.
    local -i i=2 ret=1
    while ((i < CURRENT)) && [[ ${words[i]} == (+*|--dry-run) ]]; do
        ((i++))
    done

    if ((i == CURRENT)) && [[ ${words[i]} == -* ]]; then
        local -a own=(
            '--dry-run:print the environment and command instead of running it'
            '--completions:print the shell completion script'
        )
        _describe -o 'cargo asan option' own && ret=0
    elif ((CURRENT == i + 1)) && [[ ${words[i]} == --completions ]]; then
        compadd bash zsh
        return
    fi

    words=(cargo "${(@)words[i,-1]}")
    ((CURRENT -= i - 2))
    _cargo && ret=0
    return ret
}
