cmake_minimum_required(VERSION 3.16)

if(NOT DEFINED CMAKE_TOOLCHAIN_FILE)
    set(CMAKE_TOOLCHAIN_FILE "${CMAKE_CURRENT_SOURCE_DIR}/toolchain_arm_gd32fx_clang.cmake")
endif()

project(lnDSOBootloader LANGUAGES C CXX ASM)

set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

find_package(Python3 COMPONENTS Interpreter REQUIRED)

option(USE_GD32_CRYSTALLESS "Use GD32 internal 48 MHz RC oscillator (crystal-less USB)" OFF)

# MCU / memory layout parameters (used by configure_file templates)
set(LN_MCU_RAM_SIZE 20)
set(LN_MCU_FLASH_SIZE 188)
set(LN_MCU_EEPROM_SIZE 2)
set(LN_BOOTLOADER_SIZE 16)
set(LN_MCU_SPEED 72000000)

set(BOOTLOADER_SIZE 8)
set(APP_SIZE 240)
set(APP_START 0x8000000)

configure_file(flash_config.h.in "${CMAKE_CURRENT_BINARY_DIR}/flash_config.h" @ONLY)
configure_file(src_common/memory_config.h.in "${CMAKE_CURRENT_BINARY_DIR}/memory_config.h" @ONLY)
configure_file(clang.lld.in "${CMAKE_CURRENT_BINARY_DIR}/linker_script.ld" @ONLY)

# Shared compile settings for all bootloader targets
add_library(bootloader_common INTERFACE)
target_include_directories(bootloader_common INTERFACE
    "${CMAKE_CURRENT_SOURCE_DIR}"
    "${CMAKE_CURRENT_BINARY_DIR}"
    "${CMAKE_CURRENT_SOURCE_DIR}/esprit_mini/include"
)
target_compile_definitions(bootloader_common INTERFACE
    VERSION="0.1"
    LN_ARCH=LN_ARCH_ARM
    LN_MCU_SPEED=${LN_MCU_SPEED}
    ENABLE_CHECKSUM
    $<$<BOOL:${USE_GD32_CRYSTALLESS}>:USE_GD32_CRYSTALLESS>
)
target_compile_options(bootloader_common INTERFACE -fno-builtin-memcpy)

# Minimal Esprit HAL
add_library(miniEsprit STATIC
    esprit_mini/systemHelper.cpp
    esprit_mini/lnGPIO.cpp
    esprit_mini/systemAlloc.cpp
    esprit_mini/lnRCU.cpp
    esprit_mini/lnCpuID_arm_gd32fx.cpp
    esprit_mini/lnIRQ_arm_gd32fx.cpp
)
target_link_libraries(miniEsprit PUBLIC bootloader_common)

include(stage2_ili.cmake)
target_link_libraries(ili PUBLIC bootloader_common)

# Stage 2: RAM-resident USB DFU handler (embedded into Stage 1)
add_executable(swindle_gd_stage2
    arm_gd32fx/vector_table.S
    src_stage2/usb.cpp
    src_stage2/dfu.cpp
    src_common/stubs.cpp
)
target_include_directories(swindle_gd_stage2 PRIVATE src_common src_stage2)
target_link_libraries(swindle_gd_stage2 PRIVATE ili miniEsprit c m)
target_link_options(swindle_gd_stage2 PRIVATE
    "-T${CMAKE_CURRENT_SOURCE_DIR}/linker/stage2.ld"
    "-Wl,-Map,$<TARGET_FILE:swindle_gd_stage2>.map"
)

add_custom_command(TARGET swindle_gd_stage2 POST_BUILD
    COMMAND "${CMAKE_OBJCOPY}" -Obinary "$<TARGET_FILE:swindle_gd_stage2>" "$<TARGET_FILE:swindle_gd_stage2>.bin"
    COMMAND Python3::Interpreter "${CMAKE_CURRENT_SOURCE_DIR}/tools/bin2h.py" "$<TARGET_FILE:swindle_gd_stage2>.bin" > "${CMAKE_CURRENT_BINARY_DIR}/stage2_payload.h"
    COMMENT "Generating stage2_payload.h"
)

# Stage 1: Flash-resident bootloader
add_executable(swindle_gd_bootloader
    src_stage1/main.cpp
    src_stage1/ch32_crc.c
    src_common/stubs.cpp
    arm_gd32fx/start.S
    arm_gd32fx/start.cpp
    arm_gd32fx/vector_table.S
)
add_dependencies(swindle_gd_bootloader swindle_gd_stage2)
target_include_directories(swindle_gd_bootloader PRIVATE src_common src_stage1)
target_link_libraries(swindle_gd_bootloader PRIVATE miniEsprit m)
target_link_options(swindle_gd_bootloader PRIVATE
    "-T${CMAKE_CURRENT_BINARY_DIR}/linker_script.ld"
    "-Wl,-Map,$<TARGET_FILE:swindle_gd_bootloader>.map"
)

if(USE_GD32_CRYSTALLESS)
    set_target_properties(swindle_gd_bootloader PROPERTIES OUTPUT_NAME swindle_gd_bootloader_arm_nocrystal)
else()
    set_target_properties(swindle_gd_bootloader PROPERTIES OUTPUT_NAME swindle_gd_bootloader_arm)
endif()

add_custom_command(TARGET swindle_gd_bootloader POST_BUILD
    COMMAND "${CMAKE_OBJCOPY}" -Obinary "$<TARGET_FILE:swindle_gd_bootloader>" "$<TARGET_FILE:swindle_gd_bootloader>.bin"
    COMMAND "${CMAKE_SIZE}" --format=berkeley "$<TARGET_FILE:swindle_gd_bootloader>"
    COMMENT "Generating binary and memory summary"
)
