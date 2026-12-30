import csv
import os
import tempfile
import unittest

import helpers
from gamepulse import history


class HistoryTests(unittest.TestCase):
	def test_taille_maximale(self):
		hist = history.History(size=3)
		for value in range(5):
			hist.push(helpers.make_sample(cpu_pct=float(value)))
		self.assertEqual(hist.values("cpu"), [2.0, 3.0, 4.0])
		self.assertEqual(len(hist), 3)

	def test_sans_carte_graphique(self):
		hist = history.History()
		hist.push(helpers.make_sample(gpu=None))
		self.assertEqual(hist.values("gpu"), [0.0])
		self.assertEqual(hist.values("temp"), [0.0])


class RowTests(unittest.TestCase):
	def test_nombre_de_colonnes(self):
		row = history.sample_to_row(helpers.make_sample())
		self.assertEqual(len(row), len(history.COLUMNS))

	def test_sans_gpu_valeurs_vides(self):
		row = history.sample_to_row(helpers.make_sample(gpu=None))
		self.assertEqual(len(row), len(history.COLUMNS))
		self.assertIsNone(row[3])
		self.assertIsNone(row[4])


class RunningStatTests(unittest.TestCase):
	def test_stats(self):
		stat = history.RunningStat()
		for value in (10.0, 30.0, 20.0):
			stat.add(value)
		self.assertEqual(stat.minimum, 10.0)
		self.assertEqual(stat.maximum, 30.0)
		self.assertEqual(stat.average, 20.0)
		self.assertEqual(stat.count, 3)


class RecorderTests(unittest.TestCase):
	def test_session_complete(self):
		with tempfile.TemporaryDirectory() as folder:
			recorder = history.CsvRecorder(folder)
			self.assertFalse(recorder.recording)
			path = recorder.start()
			self.assertTrue(recorder.recording)
			for value in (10.0, 20.0, 30.0):
				recorder.write(helpers.make_sample(cpu_pct=value))
			summary = recorder.stop()
			self.assertFalse(recorder.recording)
			self.assertEqual(summary.rows, 3)
			self.assertEqual(summary.stats["cpu_pct"].average, 20.0)
			self.assertEqual(summary.stats["cpu_pct"].maximum, 30.0)
			with open(path, newline="", encoding="utf-8") as handle:
				lines = list(csv.reader(handle))
			self.assertEqual(len(lines), 4)
			self.assertEqual(tuple(lines[0]), history.COLUMNS)

	def test_ecriture_sans_session_ignoree(self):
		with tempfile.TemporaryDirectory() as folder:
			recorder = history.CsvRecorder(folder)
			recorder.write(helpers.make_sample())
			self.assertIsNone(recorder.stop())
			self.assertEqual(os.listdir(folder), [])

	def test_resume(self):
		with tempfile.TemporaryDirectory() as folder:
			recorder = history.CsvRecorder(folder)
			recorder.start()
			recorder.write(helpers.make_sample())
			text = history.describe(recorder.stop())
			self.assertIn("Session de", text)
			self.assertIn("CPU moy.", text)
			self.assertTrue(text.endswith("."))


class DurationTests(unittest.TestCase):
	def test_format(self):
		self.assertEqual(history.format_duration(45), "45 s")
		self.assertEqual(history.format_duration(125), "2 min 05 s")
		self.assertEqual(history.format_duration(3720), "1 h 02 min")


if __name__ == "__main__":
	unittest.main()
