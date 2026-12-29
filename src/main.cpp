// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
#include "compressed-memory.h"
#include "launches.h"
#include "power-modes.h"
#include "tasks.h"

int main(int argc, char **argv)
{
    return runApp(argc, argv, "tasks", "TasksApp", [](QApplication &app, QQmlApplicationEngine &) {
        qmlRegisterSingletonInstance("TasksApp.Core", 1, 0, "Jobs", new Jobs(&app));
        qmlRegisterSingletonInstance("TasksApp.Core", 1, 0, "PowerModes", new PowerModes(&app));
        qmlRegisterSingletonInstance("TasksApp.Core", 1, 0, "CompressedMemory", new CompressedMemory(&app));
    });
}
