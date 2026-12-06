cmake_minimum_required(VERSION 3.16)

if(NOT DEFINED CMAKE_TOOLCHAIN_FILE)
  set(CMAKE_TOOLCHAIN_FILE "${CMAKE_CURRENT_SOURCE_DIR}/toolchain_arm_gd32fx_clang.cmake")
endif()

project(lnDSOBootloader LANGUAGES C CXX ASM)

set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

find_package(Python3 COMPONENTS Interpreter REQUIRED)

option(USE_GD32_CRYSTALLESS "Use GD32 internal 48 MHz RC oscillator (crystal-less USB)" OFF)
option(USE_RUST "Build bootloader using Rust workspace in rs/" ON)

# MCU / memory layout parameters (used by configure_file templates)
set(LN_MCU_RAM_SIZE 20)
set(LN_MCU_FLASH_SIZE 188)
set(LN_MCU_EEPROM_SIZE 2)
set(LN_BOOTLOADER_SIZE 8)
set(LN_MCU_SPEED 72000000)

set(BOOTLOADER_SIZE 8)
set(APP_SIZE 120)
set(APP_START 0x8000000)

configure_file(flash_config.h.in "${CMAKE_CURRENT_BINARY_DIR}/flash_config.h" @ONLY)
configure_file(cpp/src_common/memory_config.h.in "${CMAKE_CURRENT_BINARY_DIR}/memory_config.h" @ONLY)
configure_file(clang.lld.in "${CMAKE_CURRENT_BINARY_DIR}/linker_script.ld" @ONLY)

# Shared compile settings for all bootloader targets
add_library(bootloader_common INTERFACE)
target_include_directories(bootloader_common INTERFACE
    "${CMAKE_CURRENT_SOURCE_DIR}"
    "${CMAKE_CURRENT_BINARY_DIR}"
    "${CMAKE_CURRENT_SOURCE_DIR}/cpp/esprit_mini/include"
)
target_compile_definitions(bootloader_common INTERFACE
    VERSION="0.1"
    LN_ARCH=LN_ARCH_ARM
    LN_MCU_SPEED=${LN_MCU_SPEED}
    ENABLE_CHECKSUM
    $<$<BOOL:${USE_GD32_CRYSTALLESS}>:USE_GD32_CRYSTALLESS>
)
target_compile_options(bootloader_common INTERFACE -fno-builtin-memcpy)

if(USE_RUST)
  add_subdirectory(rs)
else()
  add_subdirectory(cpp)
endif()
