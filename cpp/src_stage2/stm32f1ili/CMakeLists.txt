set(ILI_DIR "${CMAKE_CURRENT_SOURCE_DIR}/")

add_library(ili STATIC
    "${ILI_DIR}/heatshrink/heatshrink_decoder.c"
    "${ILI_DIR}/ili9341_stm32_parallel8.cpp"
)

target_include_directories(ili PUBLIC
    "${ILI_DIR}"
    "${ILI_DIR}/heatshrink"
    "${CMAKE_CURRENT_SOURCE_DIR}/../../src_common"
    "${CMAKE_CURRENT_SOURCE_DIR}/../../esprit_mini/include"
)

target_compile_definitions(ili PRIVATE
    DSO138_PLATFORM
    STM32F1
)
