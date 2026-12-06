set(CMAKE_SYSTEM_NAME Generic)
set(CMAKE_SYSTEM_PROCESSOR arm)
set(CMAKE_TRY_COMPILE_TARGET_TYPE STATIC_LIBRARY)

set(CLANG_PATH "/arm/llvm_21.1/bin" CACHE PATH "Path to LLVM/Clang ARM toolchain")
set(CLANG_VERSION "-21" CACHE STRING "Clang binary version suffix")

set(CMAKE_C_COMPILER "${CLANG_PATH}/clang${CLANG_VERSION}")
set(CMAKE_CXX_COMPILER "${CLANG_PATH}/clang++${CLANG_VERSION}")
set(CMAKE_ASM_COMPILER "${CLANG_PATH}/clang${CLANG_VERSION}")
set(CMAKE_AR "${CLANG_PATH}/llvm-ar")
set(CMAKE_RANLIB "${CLANG_PATH}/llvm-ranlib")
set(CMAKE_OBJCOPY "${CLANG_PATH}/llvm-objcopy" CACHE FILEPATH "llvm-objcopy executable")
set(CMAKE_SIZE "${CLANG_PATH}/llvm-size" CACHE FILEPATH "llvm-size executable")

set(CMAKE_EXECUTABLE_SUFFIX_C ".elf")
set(CMAKE_EXECUTABLE_SUFFIX_CXX ".elf")
set(CMAKE_EXECUTABLE_SUFFIX_ASM ".elf")

set(_ARCH_FLAGS "--target=armv7m-none-eabi -mcpu=cortex-m3 -mfloat-abi=soft")
set(_COMMON_FLAGS "${_ARCH_FLAGS} -Oz -flto -g3 -gdwarf-4 -ffunction-sections -fdata-sections")

set(CMAKE_C_FLAGS_INIT "${_COMMON_FLAGS}")
set(CMAKE_ASM_FLAGS_INIT "${_ARCH_FLAGS} -Oz -g3 -gdwarf-4 -ffunction-sections -fdata-sections")
set(CMAKE_CXX_FLAGS_INIT "${_COMMON_FLAGS} -std=gnu++11 -fno-rtti -fno-exceptions -fno-threadsafe-statics")
set(CMAKE_EXE_LINKER_FLAGS_INIT
    "-fuse-ld=lld -flto -nodefaultlibs -nostartfiles ${_ARCH_FLAGS} -Wl,--gc-sections -Wl,--unresolved-symbols=report-all -Wl,--warn-common"
)
