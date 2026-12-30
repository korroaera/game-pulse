@echo off
cd /d "%~dp0"
python -m unittest discover -s tests -v > resultat_tests.txt 2>&1
type resultat_tests.txt
echo.
echo (Le resultat est aussi dans resultat_tests.txt)
pause
