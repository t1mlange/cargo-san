#[derive(Debug)]
pub struct Sanitizer {
    /// Both the cargo subcommand and the target subdirectory.
    pub name: &'static str,
    pub title: &'static str,
    /// Separated by spaces.
    pub flags: &'static str,
    /// Whether std must be rebuilt, because rustc refuses to link crates built
    /// with this sanitizer against the prebuilt one.
    pub build_std: bool,
    pub options_var: &'static str,
    pub notes: &'static str,
}

pub const ASAN: Sanitizer = Sanitizer {
    name: "asan",
    title: "AddressSanitizer",
    flags: "-Zsanitizer=address",
    build_std: false,
    options_var: "ASAN_OPTIONS",
    notes: "\
std is not rebuilt with ASan, so accesses inside non-generic std code are not
checked. Add -Zbuild-std to the cargo command to instrument it as well (needs
the rust-src component).",
};

pub const LSAN: Sanitizer = Sanitizer {
    name: "lsan",
    title: "LeakSanitizer",
    flags: "-Zsanitizer=leak",
    build_std: false,
    options_var: "LSAN_OPTIONS",
    notes: "\
LSan reports memory that is still allocated but unreachable when the program
exits. Rustc supports it on Linux only, where `cargo asan` detects leaks too.",
};

pub const HWASAN: Sanitizer = Sanitizer {
    name: "hwasan",
    title: "HWAddressSanitizer",
    flags: "-Zsanitizer=hwaddress",
    build_std: true,
    options_var: "HWASAN_OPTIONS",
    notes: "\
HWASan finds similar bugs to ASan with less memory overhead. Rustc supports it
on few targets, mainly AArch64 Linux and Android.

std is rebuilt with HWASan, which needs the rust-src component.",
};

pub const TSAN: Sanitizer = Sanitizer {
    name: "tsan",
    title: "ThreadSanitizer",
    flags: "-Zsanitizer=thread",
    build_std: true,
    options_var: "TSAN_OPTIONS",
    notes: "\
TSan finds data races. It does not understand atomic fences and may report
false races in code using them.

std is rebuilt with TSan, which needs the rust-src component.",
};

pub const ALL: [&Sanitizer; 4] = [&ASAN, &LSAN, &HWASAN, &TSAN];
