//! Ubuntu with glibc 2.43 defaults to a newer version of these libm symbols.
//! Use the original x86-64 ABI, also provided by Debian 13 (glibc 2.41).
//! Hidden tail calls keep the original arguments and return address, without
//! exporting overrides to plugins or shipping a private copy of glibc.
core::arch::global_asm!(
    r#"
    .macro grazy_libm name
    .pushsection .text.grazy_\name,"ax",@progbits
    .symver grazy_old_\name,\name@GLIBC_2.2.5
    .globl \name
    .hidden \name
    .type \name,@function
\name:
    endbr64
    jmp grazy_old_\name@PLT
    .size \name, .-\name
    .popsection
    .endm
    grazy_libm acosf
    grazy_libm acoshf
    grazy_libm asinf
    grazy_libm atan2f
    grazy_libm coshf
    grazy_libm sinhf
    .purgem grazy_libm
"#
);

#[test]
fn compatibility_entries_forward_float_arguments() {
    let x = std::hint::black_box(0.5_f32);
    for (result, expected) in [
        (x.acos(), std::f32::consts::FRAC_PI_3),
        ((x + 1.).acosh(), 0.9624236),
        (x.asin(), std::f32::consts::FRAC_PI_6),
        (x.atan2(-1.), 2.6779451),
        (x.cosh(), 1.127626),
        (x.sinh(), 0.5210953),
    ] {
        assert!((result - expected).abs() < 1e-6);
    }
}
