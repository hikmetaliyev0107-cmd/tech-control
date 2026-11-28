@echo off
:: This script opens firewall port 8000 for Media Gear Tracker
:: It must be run as Administrator (right-click -> Run as administrator)
net session >nul 2>&1
if %errorLevel% neq 0 (
    echo Requesting administrator privileges...
    powershell -Command "Start-Process '%~f0' -Verb RunAs"
    exit /b
)

echo Opening port 8000 in Windows Firewall...
netsh advfirewall firewall add rule name="MediaGearTracker" dir=in action=allow protocol=TCP localport=8000
if %errorLevel% equ 0 (
    echo.
    echo =============================================
    echo   PORT 8000 UĞURLA AÇILDI!
    echo   Artıq başqa cihazlardan daxil ola bilərsiniz.
    echo =============================================
) else (
    echo.
    echo XƏTA: Port açıla bilmədi.
)
echo.
pause
