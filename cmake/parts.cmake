# SPDX-FileCopyrightText: 2026 Leven OS contributors
# SPDX-License-Identifier: GPL-3.0-or-later
# Fetches pinned shared parts: parts(platform design); -DPARTS=<dir> uses local copies
include(FetchContent)
set(PARTS "" CACHE PATH "Folder where platform and design sit side by side")
set(VERSION_platform main)
set(VERSION_design main)
macro(parts)
    foreach(c ${ARGN})
        if(PARTS)
            string(TOUPPER ${c} C)
            set(FETCHCONTENT_SOURCE_DIR_${C} ${PARTS}/${c})
        endif()
        # SOURCE_SUBDIR without CMakeLists: only fetch, added after the common setup
        FetchContent_Declare(${c} GIT_REPOSITORY https://github.com/Leven-OS/${c}.git GIT_TAG ${VERSION_${c}} SOURCE_SUBDIR only-sources)
        FetchContent_MakeAvailable(${c})
        foreach(p Base App)
            if(EXISTS ${${c}_SOURCE_DIR}/cmake/${p}.cmake)
                include(${${c}_SOURCE_DIR}/cmake/${p}.cmake)
            endif()
        endforeach()
        # EXCLUDE_FROM_ALL: build only what is used, install nothing foreign
        add_subdirectory(${${c}_SOURCE_DIR} ${CMAKE_BINARY_DIR}/parts/${c} EXCLUDE_FROM_ALL)
    endforeach()
endmacro()
