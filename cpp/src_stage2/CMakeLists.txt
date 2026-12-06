cmake_minimum_required(VERSION 3.16)
add_definitions(
    -DLN_ARCH=LN_ARCH_ARM
    -DLN_MCU_SPEED=${LN_MCU_SPEED}
)

target_link_libraries(miniEsprit PUBLIC bootloader_common)


# Stage 2: RAM-resident USB DFU handler (embedded into Stage 1)
add_executable(swindle_gd_stage2
    ../../arm_gd32fx/vector_table.S
    usb.cpp
    dfu.cpp
    lcd.cpp
    ../src_common/stubs.cpp
)
target_include_directories(swindle_gd_stage2 PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../src_common ${CMAKE_CURRENT_SOURCE_DIR})

add_subdirectory(stm32f1ili)

target_link_libraries(swindle_gd_stage2 PRIVATE ili miniEsprit c m)
#
set_target_properties(swindle_gd_stage2 PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/stage2"
)
target_include_directories(swindle_gd_stage2 PUBLIC ${CMAKE_CURRENT_BINARY_DIR}/stage2)
#
target_link_options(swindle_gd_stage2 PRIVATE
    "-T${CMAKE_CURRENT_SOURCE_DIR}/../../linker/stage2.ld"
    "-Wl,-Map,$<TARGET_FILE:swindle_gd_stage2>.map"
)

add_custom_command(TARGET swindle_gd_stage2 POST_BUILD
    COMMAND "${CMAKE_OBJCOPY}" -Obinary "$<TARGET_FILE:swindle_gd_stage2>" "$<TARGET_FILE:swindle_gd_stage2>.bin"
    COMMAND Python3::Interpreter "${CMAKE_CURRENT_SOURCE_DIR}/../../tools/bin2h.py" "$<TARGET_FILE:swindle_gd_stage2>.bin" > "${CMAKE_CURRENT_BINARY_DIR}/stage2_payload.h"
    COMMENT "Generating stage2_payload.h"
)

