# AGENTS.md

## Project Overview

`lnDSO_bootloader` (Swindle bootloader) is a two-stage USB DFU bootloader targeting **STM32F103** and **GD32F103** (ARM Cortex-M3) microcontrollers. It occupies the first **8 KB** of flash (`0x08000000`–`0x08002000`), leaving `0x08002000` onward for the user application.

The project is built with **CMake** and **Clang/LLD** (`armv7m-none-eabi`, `-Oz`), using a minimal subset of the Esprit HAL (`esprit_mini/`) and a stripped-down, poll-based USB DFU stack derived from `libopencm3`.

---

## Architecture: Two-Stage Bootloader

Because erasing or writing flash on STM32F1/GD32F1 stalls or conflicts with flash execution, the bootloader is split into two stages:

1. **Stage 1 (Flash-resident, `0x08000000`)**
   - Decides whether to boot the user application or enter DFU mode.
   - If DFU mode is needed, copies Stage 2 from flash into SRAM (`0x20000000`) and jumps to it.
2. **Stage 2 (RAM-resident, `0x20000000`)**
   - Runs entirely from SRAM (`linker/stage2.ld`, 20 KB RAM region) so flash can be freely erased and programmed over USB DFU.

---

## Boot Flow & DFU Entry Conditions

### Stage 1 (`src_stage1/main.cpp`, `src_stage1/ch32_crc.c`, `arm_gd32fx/start.cpp`)

1. **Startup (`arm_gd32fx/start.cpp`)**:
   - `start_c()` preserves the first 8 bytes of SRAM (`0x20000000`) before copying `.data` and zeroing `.bss`, then restores them so the application-set DFU reboot marker survives C runtime initialization.
2. **DFU Triggers (`main()` in `src_stage1/main.cpp`)**:
   - **RAM magic marker**: `0xDEADBEEFCC00FFEEULL` at `0x20000000` (cleared after reading via `clear_reboot_flags()`).
   - **Hardware pin**: `PB14` (`FORCE_DFU_IO`) pulled low (configured as `lnINPUT_PULLUP`).
   - **Invalid stack pointer**: Application initial MSP (`base_addr[0]` at `0x08002000`) does not point to SRAM (`(sig >> 20) != 0x200`).
   - **CRC32 mismatch** (`ENABLE_CHECKSUM` enabled in `CMakeLists.txt`):
     - Reads `imageSize` (`base_addr[2]`, offset `0x08`) and `checksum` (`base_addr[3]`, offset `0x0C`).
     - Unless `imageSize == 0x1234 && checksum == 0x5678` (no-hash sentinel), computes hardware CRC32 (`ch32_crc()` using peripheral `0x40023000`) over `&base_addr[4]` for `imageSize >> 2` 32-bit words and compares against `checksum`.
3. **Chaining (`chain_to()`)**:
   - Sets `VTOR` (`0xE000ED08`), loads MSP/PSP, and branches to the target reset handler.
   - Valid app: chains to `APP_ADDRESS` (`0x08002000`).
   - DFU mode: copies `stage2_payload` (embedded from `stage2_payload.h`) to `0x20000000` and chains to `0x20000000`.

### Stage 2 (`src_stage2/`)

1. **Initialization (`stage2_entry()` in `src_stage2/dfu.cpp`)**:
   - Zeros `.bss`, identifies MCU vendor and flash size (`lnCpuID::identify()`), and configures clocks (`src_stage2/clocking.h`):
     - Default: 8 MHz HSE × 9 = **72 MHz** (`clock_setup_in_hse_8mhz_out_72mhz()`).
     - `USE_GD32_CRYSTALLESS`: HSI/2 × 9 PLL + GD32 internal **48 MHz IRC48M** for USB (`clock_setup_in_hsi_48mhz()`).
   - Configures 1 kHz SysTick for `sysTick` / `lnDelayMs()`.
2. **USB Re-enumeration & Descriptors (`runDfu()` in `src_stage2/dfu.cpp`)**:
   - Pulls `PA12` (USB D+) low for 300 ms, then sets it floating.
   - Generates USB serial number `SWIND_<18 hex digits>` from the 96-bit UID at `0x1FFFF7E8`.
   - Builds the DfuSe memory layout string dynamically (e.g. `@Internal Flash /0x08000000/...`) using detected flash size and page size (1 KB for STM32, 2 KB for GD32).
   - VID/PID: `0x1d50` / `0x6031` (`src_stage2/usb_vid_pid.h`).
3. **USB & DFU Stack (`src_stage2/usb.cpp`, `src_stage2/usb.h`, `src_stage2/dfu.cpp`)**:
   - Poll-based (`do_usb_poll()`, no USB interrupts) USB FS peripheral driver using Packet Memory Area (PMA) and EP0 control transfers.
   - Implements DFU 1.1a (`DFU_DNLOAD`, `DFU_UPLOAD`, `DFU_GETSTATUS`, `DFU_CLRSTATUS`, `DFU_GETSTATE`, `DFU_ABORT`, `DFU_DETACH`) with ST DfuSe extensions (`CMD_SETADDR = 0x21`, `CMD_ERASE = 0x41`) and `DFU_TRANSFER_SIZE = 4096`.
   - On `STATE_DFU_MANIFEST` (zero-length `DFU_DNLOAD` or `DFU_DETACH`), triggers a full system reset via `SCB->AIRCR` (`_full_system_reset()`).
   - Blinks status LEDs (`PC13` or `PA0` when crystalless, `PA8`, `PB13`) every 100 ms in the main poll loop.
4. **Flash Programming (`src_stage2/flash.h`)**:
   - Restricts all erases/writes to `[0x08002000, 0x08000000 + flashSize)`.
   - Uses 32-bit programming (`_flash_program_buffer_gd32()`) on GD32 when address and length are 4-byte aligned, and 16-bit half-word programming (`_flash_program_buffer()`) on STM32.
   - Supports optional compile-time flags: `ENABLE_DFU_UPLOAD`, `ENABLE_SAFEWRITE`, `ENABLE_PROTECTIONS`.

---

## Directory & File Structure

| Path | Purpose |
| :--- | :--- |
| `CMakeLists.txt` | Top-level CMake config; builds `miniEsprit`, `ili`, `swindle_gd_stage2`, generates `stage2_payload.h`, and links `swindle_gd_bootloader`. |
| `toolchain_arm_gd32fx_clang.cmake` | Standard CMake toolchain file for Clang/LLD (`armv7m-none-eabi`, Cortex-M3, `-Oz`). |
| `stage2_ili.cmake` | `ili` static library config (`heatshrink_decoder.c` / optional ILI9341 driver). |
| `ci_run.sh` | Clean build helper (`cmake -B build && cmake --build build -j4`). |
| `flash_config.h.in` | Template for `flash_config.h` (`FLASH_BOOTLDR_SIZE_KB = 8`, `FLASH_APP_SIZE_KB = 240`). |
| `clang.lld.in` | Linker script template for Stage 1 (flash-resident). |
| `linker/stage2.ld` | Linker script for Stage 2 (RAM-resident at `0x20000000`). |
| `tools/bin2h.py` | Converts `swindle_gd_stage2.bin` into `stage2_payload.h` C byte array. |
| `src_common/` | Shared register/clock macros (`registers.h`, `memory_config.h.in`) and minimal libc/delay stubs (`stubs.cpp`). |
| `src_stage1/` | Stage 1 entry (`main.cpp`) and hardware CRC32 (`ch32_crc.c`). |
| `src_stage2/` | Stage 2 DFU (`dfu.cpp`), USB stack (`usb.cpp`, `usb.h`), flash driver (`flash.h`), clocking (`clocking.h`), descriptors (`dfu_name.h`, `usb_vid_pid.h`). |
| `src_stage2/stm32f1ili/` | ILI9341 parallel-8 LCD driver + `heatshrink` decoder (`stage2_ili.cmake`), linked into Stage 2 (`lcdRun` declared in `dfu.cpp`, currently unused). |
| `arm_gd32fx/` | Cortex-M3 startup (`start.cpp`, `start.S`) and vector table (`vector_table.S`). |
| `esprit_mini/` | Minimal Esprit HAL (GPIO, RCU, CpuID, IRQ, system helpers). |

---

## Building

```bash
./ci_run.sh
```

Or manually:

```bash
cmake -B build
cmake --build build -j4
```

Optional CMake flags:
- `-DUSE_GD32_CRYSTALLESS=ON`: Uses internal 48 MHz RC oscillator (IRC48M) for USB and `PA0` for LED; outputs `swindle_gd_bootloader_arm_nocrystal.elf`.
