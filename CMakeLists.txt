# SPDX-FileCopyrightText: 2026 Project authors
# SPDX-License-Identifier: GPL-3.0-or-later
cmake_minimum_required(VERSION 3.24)
project(tasks VERSION 26.12.7 LANGUAGES C CXX)
if(PROJECT_IS_TOP_LEVEL)
    set(PLATFORM_CASTI "services")
    include(cmake/parts.cmake)
    parts(platform design)
    enable_testing()
endif()

# SPDX-FileCopyrightText: 2026 Leven OS contributors
# SPDX-License-Identifier: GPL-3.0-or-later
apps(tasks TasksApp
    FILES src/main.cpp src/tasks.cpp src/tasks.h src/list.h
    QML qml/Main.qml qml/Sidebar.qml qml/Table.qml qml/Line.qml qml/Performance.qml qml/Graph.qml
    LIBRARIES services)
