import os
import tempfile
import unittest

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import helpers  # noqa: E402
from PySide6.QtCore import QEventLoop, Qt, QTimer  # noqa: E402
from PySide6.QtWidgets import QApplication  # noqa: E402

from gamepulse import theme  # noqa: E402
from gamepulse.layouts import LAYOUTS  # noqa: E402
from gamepulse.sampler import SamplerThread  # noqa: E402
from gamepulse import widgets  # noqa: E402
from gamepulse.sensors import ProcInfo  # noqa: E402
from gamepulse.window import MainWindow, OverlayWindow  # noqa: E402

APP = QApplication.instance() or QApplication([])


def pixel_variety(widget):
	"""Nombre de couleurs differentes dans l'image du widget (0 ou 1 = rien dessine)."""
	image = widget.grab().toImage()
	colors = set()
	for x in range(0, image.width(), 7):
		for y in range(0, image.height(), 7):
			colors.add(image.pixel(x, y))
	return len(colors)


class WidgetTests(unittest.TestCase):
	def test_icone(self):
		self.assertFalse(widgets.make_app_pixmap(64).isNull())

	def test_police(self):
		self.assertTrue(widgets.choose_font_family())
		self.assertEqual(widgets.make_font(13).pixelSize(), 13)

	def test_jauge(self):
		gauge = widgets.GaugeWidget("CPU")
		gauge.resize(180, 200)
		gauge.set_value(80.0, "4.0 GHz")
		gauge.shown = 80.0
		self.assertEqual(gauge.value, 80.0)
		self.assertAlmostEqual(gauge.fraction(), 0.8)
		self.assertGreater(pixel_variety(gauge), 2)

	def test_jauge_sans_valeur(self):
		gauge = widgets.GaugeWidget("GPU")
		gauge.resize(180, 200)
		gauge.set_value(None, "")
		self.assertEqual(gauge.fraction(), 0.0)
		self.assertEqual(gauge.color(), gauge.theme.dim)
		self.assertFalse(gauge.grab().isNull())

	def test_jauge_temperature(self):
		gauge = widgets.GaugeWidget("TEMP", unit="\u00b0C", kind="temp")
		gauge.shown = 95.0
		gauge.value = 95.0
		self.assertEqual(gauge.color(), theme.temp_color(95.0, gauge.theme))

	def test_courbes(self):
		graph = widgets.GraphWidget([("cpu", "CPU", "cpu"), ("gpu", "GPU", "gpu")], size=60)
		graph.resize(500, 220)
		graph.set_all({"cpu": [10, 50, 90, 40], "gpu": [5, 25, 55, 95]})
		self.assertGreater(pixel_variety(graph), 2)

	def test_liste_de_processus(self):
		plist = widgets.ProcessList(max_rows=2)
		plist.resize(300, 120)
		plist.set_rows([ProcInfo("a", 10.0, 100.0), ProcInfo("b", 5.0, 2000.0), ProcInfo("c", 1.0, 1.0)])
		self.assertEqual(len(plist.rows), 2)
		self.assertFalse(plist.grab().isNull())


class WindowTests(unittest.TestCase):
	def make_window(self, folder):
		return MainWindow({"theme": "cyber"}, start_sampler=False, persist=False, record_folder=folder)

	def test_mesure_affichee(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			window.apply_sample(helpers.make_sample())
			self.assertEqual(window.samples_received, 1)
			self.assertEqual(window.gauge_cpu.value, 42.0)
			self.assertEqual(window.gauge_temp.value, 61.0)
			self.assertEqual(window.chips["power"].value_label.text(), "120 W")
			self.assertEqual(len(window.process_list.rows), 2)
			self.assertIn("Tout va bien", window.diag_label.text())
			self.assertGreater(pixel_variety(window), 5)

	def test_sans_carte_nvidia(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			window.apply_sample(helpers.make_sample(gpu=None))
			self.assertIsNone(window.gauge_gpu.value)
			self.assertEqual(window.chips["power"].value_label.text(), "--")
			self.assertIn("NVIDIA", window.diag_label.text())

	def test_diagnostic_probleme(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			window.apply_sample(helpers.make_sample(ram_pct=97.0))
			self.assertIn("Mémoire presque pleine", window.diag_label.text())

	def test_changement_de_theme(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			window.apply_sample(helpers.make_sample())
			seen = [window.theme.key]
			for _ in range(3):
				window.cycle_theme()
				seen.append(window.theme.key)
				self.assertFalse(window.grab().isNull())
			self.assertEqual(seen, ["cyber", "toxic", "rage", "cyber"])
			self.assertEqual(window.settings["theme"], "cyber")

	def test_enregistrement(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			button = window.title_bar.rec_button
			button.setChecked(True)
			self.assertTrue(window.recorder.recording)
			window.apply_sample(helpers.make_sample())
			window.apply_sample(helpers.make_sample())
			button.setChecked(False)
			self.assertFalse(window.recorder.recording)
			self.assertIn("Session de", window.status_label.text())
			self.assertEqual(len(os.listdir(folder)), 1)

	def test_overlay(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			window.apply_sample(helpers.make_sample())
			window.title_bar.overlay_button.setChecked(True)
			self.assertTrue(window.overlay.isVisible())
			self.assertTrue(window.settings["overlay"])
			window.title_bar.overlay_button.setChecked(False)
			self.assertFalse(window.overlay.isVisible())

	def test_overlay_ferme_par_double_clic(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			window.title_bar.overlay_button.setChecked(True)
			window.overlay.hide()
			window.overlay.closed.emit()
			self.assertFalse(window.title_bar.overlay_button.isChecked())
			self.assertFalse(window.settings["overlay"])

	def test_fermeture_arrete_l_enregistrement(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			window.title_bar.rec_button.setChecked(True)
			window.close()
			self.assertFalse(window.recorder.recording)


class LayoutAndPinTests(unittest.TestCase):
	def make_window(self, folder, **settings):
		data = {"theme": "cyber"}
		data.update(settings)
		return MainWindow(data, start_sampler=False, persist=False, record_folder=folder)

	def test_changement_de_disposition(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			window.apply_sample(helpers.make_sample())
			expected = [("compact", True), ("cockpit", False), ("classic", False)]
			seen = [window.layout_key]
			for key, hidden in expected:
				window.cycle_layout()
				seen.append(window.layout_key)
				window.apply_sample(helpers.make_sample())
				self.assertEqual(window.layout_key, key)
				self.assertEqual(window.proc_card.isHidden(), hidden)
				self.assertEqual(window.chip_list[0].isHidden(), hidden)
				self.assertEqual(window.minimumWidth(), LAYOUTS[key].min_size[0])
				self.assertFalse(window.grab().isNull())
			self.assertEqual(seen, ["classic", "compact", "cockpit", "classic"])
			self.assertEqual(window.settings["layout"], "classic")

	def test_disposition_depuis_les_reglages(self):
		with tempfile.TemporaryDirectory() as folder:
			self.assertEqual(self.make_window(folder, layout="cockpit").layout_key, "cockpit")
			self.assertEqual(self.make_window(folder, layout="inconnue").layout_key, "classic")

	def test_epingler(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			pin = Qt.WindowType.WindowStaysOnTopHint
			self.assertFalse(bool(window.windowFlags() & pin))
			window.title_bar.pin_button.setChecked(True)
			self.assertTrue(bool(window.windowFlags() & pin))
			self.assertTrue(window.settings["always_on_top"])
			window.title_bar.pin_button.setChecked(False)
			self.assertFalse(bool(window.windowFlags() & pin))

	def test_epingle_depuis_les_reglages(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder, always_on_top=True)
			self.assertTrue(window.title_bar.pin_button.isChecked())

	def test_enregistrement_une_ligne_par_seconde(self):
		with tempfile.TemporaryDirectory() as folder:
			window = self.make_window(folder)
			window.title_bar.rec_button.setChecked(True)
			for offset in (0.0, 0.5, 1.2):
				window.apply_sample(helpers.make_sample(timestamp=1000.0 + offset))
			window.title_bar.rec_button.setChecked(False)
			path = os.path.join(folder, os.listdir(folder)[0])
			with open(path, encoding="utf-8") as handle:
				self.assertEqual(len(handle.readlines()), 3)


class SamplerTests(unittest.TestCase):
	def test_mesures_regulieres(self):
		received = []
		sampler = SamplerThread(0.5)
		sampler.sample.connect(received.append)
		loop = QEventLoop()
		QTimer.singleShot(3200, loop.quit)
		sampler.start()
		loop.exec()
		sampler.stop()
		self.assertGreaterEqual(len(received), 4)
		stamps = [s.timestamp for s in received]
		gaps = [b - a for a, b in zip(stamps, stamps[1:])]
		self.assertLess(max(gaps), 1.2)
		self.assertTrue(any(s.top for s in received))


class OverlayTests(unittest.TestCase):
	def test_dessin(self):
		overlay = OverlayWindow()
		overlay.update_sample(helpers.make_sample())
		self.assertEqual(len(overlay.rows), 4)
		self.assertFalse(overlay.grab().isNull())

	def test_sans_gpu(self):
		overlay = OverlayWindow()
		overlay.update_sample(helpers.make_sample(gpu=None))
		self.assertEqual(overlay.rows[1][1], "N/A")


if __name__ == "__main__":
	unittest.main()
