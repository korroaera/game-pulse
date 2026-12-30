"""Fabrique assets/icon.ico a partir du dessin de l'application (utilise par build.bat)."""

import os
import sys

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
sys.path.insert(0, os.path.join(ROOT, "src"))

from PySide6.QtGui import QGuiApplication  # noqa: E402

app = QGuiApplication([])

from gamepulse.widgets import make_app_pixmap  # noqa: E402

os.makedirs(os.path.join(ROOT, "assets"), exist_ok=True)
target = os.path.join(ROOT, "assets", "icon.ico")
saved = make_app_pixmap(256).save(target, "ICO")
print("Icone creee :" if saved else "ECHEC de la creation de l'icone :", os.path.abspath(target))
sys.exit(0 if saved else 1)
