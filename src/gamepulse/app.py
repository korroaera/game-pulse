"""Point d'entree de Game Pulse."""

import os
import sys


def _selftest_report(path, text):
	if not path:
		return
	try:
		with open(path, "w", encoding="utf-8") as handle:
			handle.write(text + "\n")
	except OSError:
		pass


def _finish_selftest(app, window, report_path):
	"""Verifie que la fenetre a bien recu des mesures et sait se dessiner."""
	has_gpu = bool(window.last_sample is not None and window.last_sample.gpu is not None)
	image_ok = not window.grab().isNull()
	ok = window.samples_received >= 1 and image_ok
	text = "%s mesures=%d image=%s gpu=%s" % (
		"OK" if ok else "ECHEC",
		window.samples_received,
		"oui" if image_ok else "non",
		"oui" if has_gpu else "non",
	)
	_selftest_report(report_path, text)
	window.persist = False
	window.close()
	app.exit(0 if ok else 1)


def main(argv=None):
	argv = list(sys.argv[1:] if argv is None else argv)
	selftest = None
	if "--selftest" in argv:
		index = argv.index("--selftest")
		selftest = argv[index + 1] if index + 1 < len(argv) else ""
		os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

	from PySide6.QtCore import QTimer
	from PySide6.QtGui import QIcon
	from PySide6.QtWidgets import QApplication

	from . import APP_NAME
	from . import settings as settings_store
	from .widgets import choose_font_family, make_app_pixmap, make_font
	from .window import MainWindow

	app = QApplication(sys.argv[:1])
	app.setApplicationName(APP_NAME)
	choose_font_family()
	app.setFont(make_font(13))
	app.setWindowIcon(QIcon(make_app_pixmap(256)))

	if selftest is None:
		data = settings_store.load()
	else:
		data = dict(settings_store.DEFAULTS)
	window = MainWindow(data, persist=(selftest is None))
	window.show()
	if selftest is not None:
		QTimer.singleShot(3500, lambda: _finish_selftest(app, window, selftest))
	return app.exec()
