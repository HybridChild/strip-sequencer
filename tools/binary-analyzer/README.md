# binary-analyzer

Checks what the library links, and measures the flash it takes, on the Cortex-M0+ (`thumbv6m-none-eabi`) and the Cortex-M4F (`thumbv7em-none-eabihf`).

```bash
./analyze.sh           # the check, which CI runs
./generate_report.sh   # writes reports/binary_report.md
```

Both scripts install the targets and `llvm-tools` if needed. `test-binary/` holds a program for each of them.

## The Check

Nothing in the library may link a panic, a soft-float routine, a 64-bit division or `memmove()`. All four cost flash, and `memmove()` is 1.3 KB. Soft-float routines and 64-bit divisions are slow as well, and a panic would be a way for the frame loop to fail. [DESIGN.md](../../docs/DESIGN.md#the-rust-around-it) says what the library does instead.

The script fails if `src/main.rs` links a symbol that matches `FORBIDDEN` on either target, and prints it. An `f32` shows only on the Cortex-M0+, because the Cortex-M4F has instructions for it.

**The check sees only what the program calls**, so a new entry point of the library has to be called there too. Pass its arguments and its result through `core::hint::black_box`, or the compiler works out the call and links nothing. `build_const()` is the exception: it is meant to panic, so it is only called in a `static`.

## The Report

The flash is that of `src/bin/firmware.rs`, the main loop of an application that uses what most of them would. It has no runtime and no HAL, and is built once more with the cargo feature `run_time`, which adds a sequence built at run time. The sizes of the types are read from the symbols in `src/main.rs`.
