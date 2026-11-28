@echo off
title Media Gear Tracker Server
cd /d "%~dp0"
echo =======================================================
echo          MEDIA GEAR TRACKER - ISHE SALINIR
echo =======================================================
echo.
echo Komputerde acmaq ucun: http://localhost:8000
echo Telefondan (eyni Wi-Fi) acmaq ucun: http://192.168.7.181:8000
echo.
echo Server dayandirmaq ucun bu pencireni baglayin.
echo =======================================================
python -m uvicorn server:app --host 0.0.0.0 --port 8000
pause
