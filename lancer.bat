@echo off
cd /d "%~dp0"
python run.py
if errorlevel 1 (
	echo.
	echo Game Pulse s'est arrete avec une erreur. Copie le texte ci-dessus pour la signaler.
	pause
)
