# binary-analyzer

Checks that nothing in the library links a panic, a soft-float routine, a 64-bit division or `memmove()`. All four cost flash, and `memmove()` is 1.3 KB. Soft-float routines and 64-bit divisions are slow as well, and a panic would be a way for the frame loop to fail. [DESIGN.md](../../docs/DESIGN.md#the-rust-around-it) says what the library does instead.

```bash
./analyze.sh
```

The script builds `test-binary/` for the Cortex-M0+ (`thumbv6m-none-eabi`) and the Cortex-M4F (`thumbv7em-none-eabihf`), installing the targets and `llvm-tools` if needed. It fails if either binary holds a symbol that matches `FORBIDDEN`, and prints it. An `f32` shows only on the Cortex-M0+, because the Cortex-M4F has instructions for it.

**The check sees only what the test binary calls**, so a new entry point of the library has to be called there too. Pass its arguments and its result through `core::hint::black_box`, or the compiler works out the call and links nothing. `build_const()` is the exception: it is meant to panic, so it is only called in a `static`.
