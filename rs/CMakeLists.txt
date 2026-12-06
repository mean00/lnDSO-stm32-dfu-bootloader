set(Rust_CARGO_TARGET "thumbv7m-none-eabi" CACHE INTERNAL "")
add_subdirectory(corrosion)

set(STAGE2_BIN "${CMAKE_BINARY_DIR}/src_stage2/stage2/swindle_gd_stage2.elf.bin")

corrosion_import_crate(
    MANIFEST_PATH "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml"
    PROFILE "release"
    FLAGS "--offline"
)

if(USE_GD32_CRYSTALLESS)
  corrosion_set_features(stage2 NO_DEFAULT_FEATURES FEATURES crystalless)
  corrosion_set_features(stage1 NO_DEFAULT_FEATURES FEATURES crystalless)
endif()

corrosion_set_env_vars(stage1 "STAGE2_BIN_PATH=${STAGE2_BIN}")

add_executable(swindle_gd_stage2
    "${CMAKE_SOURCE_DIR}/arm_gd32fx/vector_table.S"
)
target_link_libraries(swindle_gd_stage2 PRIVATE stage2 c m)
set_target_properties(swindle_gd_stage2 PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/src_stage2/stage2"
    OUTPUT_NAME "swindle_gd_stage2"
)
target_link_options(swindle_gd_stage2 PRIVATE
    "-T${CMAKE_SOURCE_DIR}/linker/stage2.ld"
    "-Wl,-Map,$<TARGET_FILE:swindle_gd_stage2>.map"
)
add_custom_command(TARGET swindle_gd_stage2 POST_BUILD
    COMMAND "${CMAKE_OBJCOPY}" -Obinary "$<TARGET_FILE:swindle_gd_stage2>" "${STAGE2_BIN}"
    COMMENT "Generating Rust stage2 binary"
)

add_dependencies(_cargo-build_stage1 swindle_gd_stage2)

add_executable(lndso150_bootloader
    "${CMAKE_SOURCE_DIR}/arm_gd32fx/start.S"
    "${CMAKE_SOURCE_DIR}/arm_gd32fx/start.cpp"
    "${CMAKE_SOURCE_DIR}/arm_gd32fx/vector_table.S"
)
target_include_directories(lndso150_bootloader PRIVATE
    "${CMAKE_SOURCE_DIR}/cpp/src_common"
    "${CMAKE_SOURCE_DIR}/cpp/src_stage1"
)
target_link_libraries(lndso150_bootloader PRIVATE bootloader_common stage1 m)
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

find_program(CARGO_EXECUTABLE cargo REQUIRED)
add_custom_target(clippy
    COMMAND "${CMAKE_COMMAND}" -E env "STAGE2_BIN_PATH=${STAGE2_BIN}"
            "${CARGO_EXECUTABLE}" clippy
            --manifest-path "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml"
            --target "${Rust_CARGO_TARGET}"
            --target-dir "${CMAKE_BINARY_DIR}/rust_clippy_target"
            --offline
            -- -D warnings
    DEPENDS swindle_gd_stage2
    WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}"
    USES_TERMINAL
    COMMENT "Running cargo clippy on Rust workspace"
)
