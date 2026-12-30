@echo off
rem Fabrique GamePulse.exe dans le dossier dist\ (necessite Python, PySide6, psutil, pyinstaller)
cd /d "%~dp0"
python -m pip install --user --disable-pip-version-check pyinstaller psutil PySide6
python tools\make_icon.py
if errorlevel 1 goto erreur
python -m PyInstaller --noconfirm --clean --onefile --windowed --name GamePulse --icon assets\icon.ico --paths src ^
	--exclude-module PySide6.QtWebEngineCore --exclude-module PySide6.QtWebEngineWidgets ^
	--exclude-module PySide6.QtQml --exclude-module PySide6.QtQuick --exclude-module PySide6.QtPdf ^
	--exclude-module PySide6.QtMultimedia --exclude-module PySide6.Qt3DCore --exclude-module PySide6.QtCharts ^
	--exclude-module PySide6.QtDataVisualization --exclude-module PySide6.QtSql --exclude-module PySide6.QtTest ^
	run.py
if errorlevel 1 goto erreur
echo.
echo Termine : dist\GamePulse.exe
certutil -hashfile dist\GamePulse.exe SHA256
goto fin
:erreur
echo.
echo La fabrication a echoue.
:fin
pause
