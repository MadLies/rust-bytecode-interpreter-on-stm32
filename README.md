# Rust bytecode interpreter running on STM32 (with an LED-matrix display firmware)

This repository has two Rust crates.

## `vm/`: a register-based virtual machine interpreter
- 16 × 32-bit registers, 4 KiB of memory, and a custom bytecode instruction set.
- A fetch/decode/execute loop with explicit error handling: invalid instruction, invalid register, out-of-bounds memory access, and incomplete instruction.
- Works with or without `std` (`#![no_std]` feature), so the same interpreter runs on the PC and on the microcontroller.
- `examples/` includes bytecode programs with their disassembly (`hello_world`, `factorial`, `fibonacci`, `99bottles`...).

```sh
cd vm && cargo run -- examples/hello_world.bin
cargo test
```

## `tp-led-matrix/`: async firmware for STM32L475 with Embassy
- Drives an RGB LED matrix using GPIO and gamma correction.
- Uses triple buffering for tear-free display.
- Receives images over a serial port (UART).
- Draws text and shapes with `embedded-graphics`, and includes a screensaver.
- Runs the `vm` interpreter **on the microcontroller** as a background task.
- Stack: `embassy-executor`, `embassy-stm32`, `defmt` logging, `probe-rs`/J-Link debugging.

## Context
Developed for the 4SE02 course (Rust for embedded systems) at Télécom Paris, 2025-2026. The instruction set specification and the project skeleton were provided by the course. The implementation is mine.
