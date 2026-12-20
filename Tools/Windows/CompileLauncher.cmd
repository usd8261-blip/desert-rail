@echo off
setlocal
call "%~1\Auxiliary\Build\vcvars64.bat" >nul
if errorlevel 1 exit /b 1
pushd "%~2"
rc.exe /nologo /fo FirstRun.res FirstRun.rc
if errorlevel 1 exit /b 1
cl.exe /nologo /utf-8 /std:c++17 /EHsc /O2 /MT /W4 /DUNICODE /D_UNICODE "%~dp0FirstRun.cpp" FirstRun.res /Fe:DesertRail.exe /link /MANIFEST:EMBED /SUBSYSTEM:WINDOWS /DYNAMICBASE /NXCOMPAT
if errorlevel 1 exit /b 1
popd
