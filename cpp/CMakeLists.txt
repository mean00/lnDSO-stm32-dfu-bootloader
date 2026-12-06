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

# Stage 1: Flash-resident bootloader
add_executable(lndso150_bootloader
    src_stage1/main.cpp
    src_stage1/ch32_crc.c
    src_common/stubs.cpp
    "${CMAKE_SOURCE_DIR}/arm_gd32fx/start.S"
    "${CMAKE_SOURCE_DIR}/arm_gd32fx/start.cpp"
    "${CMAKE_SOURCE_DIR}/arm_gd32fx/vector_table.S"
)
add_subdirectory(src_stage2)
add_dependencies(lndso150_bootloader swindle_gd_stage2)
target_include_directories(lndso150_bootloader PRIVATE
    src_common
    src_stage1
    "${CMAKE_CURRENT_BINARY_DIR}/src_stage2"
)
target_link_libraries(lndso150_bootloader PRIVATE miniEsprit m)
target_link_options(lndso150_bootloader PRIVATE
    "-T${CMAKE_BINARY_DIR}/linker_script.ld"
    "-Wl,-Map,$<TARGET_FILE:lndso150_bootloader>.map"
)

if(USE_GD32_CRYSTALLESS)
  set_target_properties(lndso150_bootloader PROPERTIES OUTPUT_NAME lndso150_bootloader_arm_nocrystal)
else()
  set_target_properties(lndso150_bootloader PROPERTIES OUTPUT_NAME lndso150_bootloader_arm)
endif()

add_custom_command(TARGET lndso150_bootloader POST_BUILD
    COMMAND "${CMAKE_OBJCOPY}" -Obinary "$<TARGET_FILE:lndso150_bootloader>" "$<TARGET_FILE:lndso150_bootloader>.bin"
    COMMAND "${CMAKE_SIZE}" --format=berkeley "$<TARGET_FILE:lndso150_bootloader>"
    COMMENT "Generating binary and memory summary"
)
