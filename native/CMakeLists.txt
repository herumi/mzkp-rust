# The static library of the C API of mzkp for build.rs.
# mcl is built by its CMakeLists.txt and the sources of mzkp are compiled with the PUBLIC definitions of mcl_st,
# so that both have the same options (the layout of the classes of mcl depends on them).
cmake_minimum_required(VERSION 3.15)
project(mzkp_rust LANGUAGES CXX C ASM)

set(MZKP_DIR "" CACHE PATH "the directory of mzkp")
set(MZKP_MCL_DIR "" CACHE PATH "the directory of mcl")
option(MZKP_IVC "build the C API of the IVC (mzkp.h)" ON)
option(MZKP_GROTH16 "build the C API of Groth16 (groth16.h)" ON)

if(NOT EXISTS "${MZKP_DIR}/src/mzkp.cpp")
	message(FATAL_ERROR "MZKP_DIR=${MZKP_DIR} is not the directory of mzkp")
endif()
if(NOT EXISTS "${MZKP_MCL_DIR}/CMakeLists.txt")
	message(FATAL_ERROR "MZKP_MCL_DIR=${MZKP_MCL_DIR} is not the directory of mcl")
endif()

# MCL_FP_BIT, MCL_FR_BIT and MCL_USE_GRUMPKIN are given by build.rs
add_subdirectory("${MZKP_MCL_DIR}" mcl EXCLUDE_FROM_ALL)

# common.cpp has the functions of mzkp/common.h, which every configuration needs
set(MZKP_SRC "${MZKP_DIR}/src/common.cpp")
if(MZKP_IVC)
	list(APPEND MZKP_SRC "${MZKP_DIR}/src/mzkp.cpp")
endif()
if(MZKP_GROTH16)
	list(APPEND MZKP_SRC "${MZKP_DIR}/src/groth16.cpp")
endif()
if(MSVC)
	# the same runtime library as mcl (MCL_MSVC_RUNTIME_DLL is its option: /MD if ON, /MT if OFF);
	# CMAKE_MSVC_RUNTIME_LIBRARY set in the directory of mcl is not visible here
	set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>$<$<BOOL:${MCL_MSVC_RUNTIME_DLL}>:DLL>")
endif()
add_library(mzkp STATIC ${MZKP_SRC})
set_target_properties(mzkp PROPERTIES
	CXX_STANDARD 17
	CXX_STANDARD_REQUIRED ON
	CXX_EXTENSIONS OFF
	POSITION_INDEPENDENT_CODE ON
	ARCHIVE_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/lib")
target_include_directories(mzkp PRIVATE "${MZKP_DIR}/include")
target_link_libraries(mzkp PUBLIC mcl_st)
if(MSVC)
	target_compile_options(mzkp PRIVATE /O2 /EHsc /DNDEBUG /Zc:__cplusplus /D_CRT_SECURE_NO_WARNINGS)
else()
	target_compile_options(mzkp PRIVATE -O3 -DNDEBUG)
endif()
