cmake_minimum_required(VERSION 3.22)
project(yuos-notes LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
set(CMAKE_SKIP_RPATH ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Widgets WebChannel WebEngineCore WebEngineWidgets)

add_executable(yuos-notes src/main.cpp src/notes.qrc)
target_link_libraries(yuos-notes PRIVATE
    Qt6::Core Qt6::Gui Qt6::Widgets Qt6::WebChannel Qt6::WebEngineCore Qt6::WebEngineWidgets
)

include(GNUInstallDirs)
install(TARGETS yuos-notes RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR})
install(FILES data/com.yuos.Notes.desktop DESTINATION ${CMAKE_INSTALL_DATADIR}/applications)
install(FILES data/com.yuos.Notes.svg DESTINATION ${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps)
