@echo off
setlocal
cd /d "%~dp0"
for /f "usebackq delims=" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "CPU_TEMP_VS=%%i"
if not defined CPU_TEMP_VS exit /b 1
call "%CPU_TEMP_VS%\VC\Auxiliary\Build\vcvars64.bat" || exit /b 1
for /f "delims=" %%i in ('dir /b /ad /o-n "%ProgramFiles%\dotnet\packs\Microsoft.NETCore.App.Host.win-x64\8.*"') do if not defined CPU_TEMP_HOST_VER set "CPU_TEMP_HOST_VER=%%i"
if not defined CPU_TEMP_HOST_VER exit /b 1
set "CPU_TEMP_HOST=%ProgramFiles%\dotnet\packs\Microsoft.NETCore.App.Host.win-x64\%CPU_TEMP_HOST_VER%\runtimes\win-x64\native"
if not exist dist mkdir dist
if not exist managed\obj mkdir managed\obj
cl /nologo /std:c++20 /O2 /MT /EHsc /W4 /LD /I"%CPU_TEMP_HOST%" /I"..\..\omni-led-api" /Fo:managed\obj\cpu_temp.obj cpu_temp.cpp /link /OUT:dist\cpu_temp.dll /IMPLIB:managed\obj\cpu_temp.lib "%CPU_TEMP_HOST%\libnethost.lib" advapi32.lib
