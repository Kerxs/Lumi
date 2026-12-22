cmake_minimum_required(VERSION 3.5.0)
project(lumi CXX)
set(CMAKE_CXX_STANDARD 17)

# liblumi_core.a comes from rust/crates/xxt-ffi (build_harmony.sh puts it there)
set(CORE ${CMAKE_CURRENT_SOURCE_DIR}/../../../rust/${OHOS_ARCH}/liblumi_core.a)
add_library(lumi_core STATIC IMPORTED)
set_target_properties(lumi_core PROPERTIES IMPORTED_LOCATION ${CORE})

add_library(lumi SHARED napi_init.cpp)
target_include_directories(lumi PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../../../../../rust/crates/xxt-ffi/include)
target_link_options(lumi PRIVATE -Wl,--gc-sections -Wl,--exclude-libs,ALL)
target_link_libraries(lumi PRIVATE lumi_core libace_napi.z.so unwind)
