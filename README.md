# lnDSO_bootloader

A two-stage USB DFU bootloader for the **DSO138** (STM32F103 / GD32F103, ARM Cortex-M3). It fits in the first **8 KB** of flash (`0x08000000`–`0x08001FFF`), leaving `0x08002000` onward (**120 KB**) for the user application.

## Features

- **Two-stage execution**: Stage 1 runs from flash; when DFU mode is triggered, it copies Stage 2 into SRAM (`0x20000000`) and runs USB + flash programming entirely from RAM.
- **DSO138 LCD status UI**: Stage 2 initializes the parallel 8-bit ILI9341/ST7789 display and shows a `heatshrink`-compressed DFU logo and animation.
- **USB DfuSe support**: Poll-based USB FS DFU 1.1a with ST DfuSe extensions (`1d50:6060`, 4 KB transfer size, auto-detects STM32 1 KB / GD32 2 KB flash pages).
- **App integrity check**: Hardware CRC32 verification of the user application before booting (with `0x1234` / `0x5678` no-hash sentinel support).
- **STM32 & GD32 support**: Auto-detects MCU vendor and supports 32-bit flash programming on GD32.

## Flash Layout

| Region | Address Range | Size |
| :--- | :--- | :--- |
| Bootloader (Stage 1 + embedded Stage 2) | `0x08000000` – `0x08001FFF` | 8 KB |
| User Application | `0x08002000` – `0x0801FFFF` | 120 KB |

## Entering DFU Mode

Keep pressed the rightmost button of the DSO150 when powering up.

The bootloader also enters DFU mode automatically if the application stack pointer at `0x08002000` is invalid or the CRC32 check fails.

## Building

Requires **CMake**, **Clang/LLD** (`armv7m-none-eabi`), and **Python 3**:

```bash
./ci_run.sh
```

Or manually:

```bash
cmake -B build
cmake --build build -j4
```

Output binaries are generated in `build/` (e.g. `swindle_gd_bootloader_arm.elf` / `.bin`).

## Flashing an Application

With the device in DFU mode (`1d50:6060`):

```bash
dfu-util -d 1d50:6060 -a 0 -s 0x08002000:leave -D firmware.bin
```

## Credits

Derived from the Swindle / STM32F103 DFU bootloader, using a minimal subset of the Esprit HAL (`esprit_mini/`), a poll-based USB DFU stack based on `libopencm3`, and `heatshrink` for bitmap decompression.
Assisted by Gemini and Deepseek.
