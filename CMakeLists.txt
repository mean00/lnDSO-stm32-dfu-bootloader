cmake_minimum_required(VERSION 3.16)

if(NOT DEFINED CMAKE_TOOLCHAIN_FILE)
  set(CMAKE_TOOLCHAIN_FILE "${CMAKE_CURRENT_SOURCE_DIR}/toolchain_arm_gd32fx_clang.cmake")
endif()

project(lnDSOBootloader LANGUAGES C ASM)

set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

option(USE_GD32_CRYSTALLESS "Use GD32 internal 48 MHz RC oscillator (crystal-less USB)" OFF)

# MCU / memory layout parameters (used by linker script template)
set(LN_MCU_RAM_SIZE 20)
set(LN_MCU_FLASH_SIZE 188)
set(LN_MCU_EEPROM_SIZE 2)
set(LN_BOOTLOADER_SIZE 8)
set(LN_MCU_SPEED 72000000)

configure_file(linker/clang.lld.in "${CMAKE_CURRENT_BINARY_DIR}/linker_script.ld" @ONLY)

# Shared compile settings for all bootloader targets
add_library(bootloader_common INTERFACE)
target_compile_options(bootloader_common INTERFACE -fno-builtin-memcpy)

add_subdirectory(rs)
