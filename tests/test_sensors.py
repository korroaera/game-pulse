import unittest

import helpers
from gamepulse import sensors
from gamepulse.formatting import format_ram, short_gpu_name


class ToFloatTests(unittest.TestCase):
	def test_nombres(self):
		self.assertEqual(sensors.to_float("54"), 54.0)
		self.assertEqual(sensors.to_float(" 37.11 "), 37.11)

	def test_valeurs_absentes(self):
		for text in ("[N/A]", "N/A", "", "[Not Supported]", "nan", "inf", None):
			self.assertIsNone(sensors.to_float(text), text)


class ParseNvidiaSmiTests(unittest.TestCase):
	def test_ligne_normale(self):
		gpu = sensors.parse_nvidia_smi("NVIDIA GeForce GTX 1070, 54, 15, 1647, 8192, 37.11, 1800, 30\n")
		self.assertEqual(gpu.name, "NVIDIA GeForce GTX 1070")
		self.assertEqual(gpu.temp_c, 54.0)
		self.assertEqual(gpu.load_pct, 15.0)
		self.assertEqual(gpu.vram_used_mb, 1647.0)
		self.assertEqual(gpu.vram_total_mb, 8192.0)
		self.assertEqual(gpu.power_w, 37.11)
		self.assertEqual(gpu.clock_mhz, 1800.0)
		self.assertEqual(gpu.fan_pct, 30.0)

	def test_valeurs_indisponibles(self):
		gpu = sensors.parse_nvidia_smi("Carte X, [N/A], 10, 100, 200, [N/A], [N/A], [N/A]")
		self.assertIsNone(gpu.temp_c)
		self.assertIsNone(gpu.power_w)
		self.assertEqual(gpu.load_pct, 10.0)

	def test_nom_avec_virgule(self):
		gpu = sensors.parse_nvidia_smi("Foo, Bar GPU, 50, 10, 1, 2, 3, 4, 5")
		self.assertEqual(gpu.name, "Foo, Bar GPU")
		self.assertEqual(gpu.temp_c, 50.0)
		self.assertEqual(gpu.fan_pct, 5.0)

	def test_sortie_invalide(self):
		self.assertIsNone(sensors.parse_nvidia_smi(""))
		self.assertIsNone(sensors.parse_nvidia_smi(None))
		self.assertIsNone(sensors.parse_nvidia_smi("NVIDIA-SMI has failed"))

	def test_vram_pct(self):
		gpu = sensors.GpuInfo(vram_used_mb=2048.0, vram_total_mb=8192.0)
		self.assertEqual(gpu.vram_pct, 25.0)
		self.assertIsNone(sensors.GpuInfo().vram_pct)


class RateTests(unittest.TestCase):
	def test_debit(self):
		self.assertEqual(sensors.rate(100, 300, 2), 100.0)

	def test_jamais_negatif(self):
		self.assertEqual(sensors.rate(500, 100, 1), 0.0)

	def test_duree_nulle(self):
		self.assertEqual(sensors.rate(0, 100, 0), 0.0)


class ProcessTests(unittest.TestCase):
	def test_regroupe_par_nom(self):
		rows = [("chrome.exe", 5.0, 100.0), ("Chrome.exe", 3.0, 50.0), ("game.exe", 20.0, 2000.0)]
		result = sensors.aggregate_processes(rows, 6)
		names = [p.name for p in result]
		self.assertEqual(names[0], "game")
		self.assertIn("chrome", names)
		chrome = [p for p in result if p.name == "chrome"]
		self.assertEqual(len(chrome), 1)
		self.assertEqual(chrome[0].count, 1)

	def test_somme_et_label(self):
		rows = [("chrome.exe", 5.0, 100.0), ("chrome.exe", 3.0, 50.0)]
		result = sensors.aggregate_processes(rows, 6)
		self.assertEqual(result[0].cpu_pct, 8.0)
		self.assertEqual(result[0].ram_mb, 150.0)
		self.assertEqual(result[0].label, "chrome (2)")

	def test_limite(self):
		rows = [("p%d.exe" % i, float(i), 1.0) for i in range(10)]
		self.assertEqual(len(sensors.aggregate_processes(rows, 4)), 4)

	def test_nom_vide(self):
		self.assertEqual(sensors.clean_name(None), "?")
		self.assertEqual(sensors.clean_name("  "), "?")


class DiagnoseTests(unittest.TestCase):
	def test_tout_va_bien(self):
		self.assertEqual(sensors.diagnose(helpers.make_sample()), [])

	def test_gpu_a_fond(self):
		sample = helpers.make_sample()
		sample.gpu.load_pct = 99.0
		self.assertTrue(any("graphique" in note for note in sensors.diagnose(sample)))

	def test_goulot_processeur(self):
		sample = helpers.make_sample(cpu_pct=96.0)
		sample.gpu.load_pct = 50.0
		self.assertTrue(any("Processeur" in note for note in sensors.diagnose(sample)))

	def test_ram_pleine(self):
		notes = sensors.diagnose(helpers.make_sample(ram_pct=95.0))
		self.assertTrue(any("Mémoire presque pleine" in note for note in notes))

	def test_vram_pleine(self):
		sample = helpers.make_sample()
		sample.gpu.vram_used_mb = 8000.0
		self.assertTrue(any("vidéo" in note for note in sensors.diagnose(sample)))

	def test_temperature(self):
		sample = helpers.make_sample()
		sample.gpu.temp_c = 88.0
		self.assertTrue(any("chaude" in note for note in sensors.diagnose(sample)))

	def test_sans_carte_nvidia(self):
		self.assertEqual(sensors.diagnose(helpers.make_sample(gpu=None)), [])


class FormatTests(unittest.TestCase):
	def test_format_rate(self):
		self.assertEqual(sensors.format_rate(0), "0 o/s")
		self.assertEqual(sensors.format_rate(2048), "2.0 Ko/s")
		self.assertEqual(sensors.format_rate(5 * 1048576), "5.0 Mo/s")

	def test_format_ram(self):
		self.assertEqual(format_ram(850), "850 Mo")
		self.assertEqual(format_ram(1536), "1.5 Go")

	def test_nom_carte(self):
		self.assertEqual(short_gpu_name("NVIDIA GeForce GTX 1070"), "GTX 1070")
		self.assertEqual(short_gpu_name("Radeon X"), "Radeon X")
		self.assertEqual(short_gpu_name(None), "")


class CollectorTests(unittest.TestCase):
	def test_mesure_reelle(self):
		collector = sensors.Collector()
		sample = collector.collect(with_processes=False)
		self.assertGreaterEqual(sample.cpu_pct, 0.0)
		self.assertLessEqual(sample.cpu_pct, 100.0)
		self.assertGreater(sample.ram_total_gb, 0.0)
		self.assertIsNone(sample.top)

	def test_processus_reels(self):
		collector = sensors.Collector()
		top = collector.top_processes(3)
		self.assertLessEqual(len(top), 3)
		self.assertGreaterEqual(len(top), 1)


if __name__ == "__main__":
	unittest.main()
