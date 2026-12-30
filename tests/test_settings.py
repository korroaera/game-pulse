import json
import os
import tempfile
import unittest

import helpers  # noqa: F401  (prepare le chemin vers src)
from gamepulse import settings


class SettingsTests(unittest.TestCase):
	def setUp(self):
		self.folder = tempfile.TemporaryDirectory()
		self.path = os.path.join(self.folder.name, "sous", "settings.json")

	def tearDown(self):
		self.folder.cleanup()

	def test_fichier_absent(self):
		self.assertEqual(settings.load(self.path), settings.DEFAULTS)

	def test_aller_retour(self):
		data = dict(settings.DEFAULTS)
		data.update(theme="rage", layout="cockpit", always_on_top=True, overlay=True)
		data.update(overlay_pos=[10, 20], window_pos=[5, 6])
		self.assertTrue(settings.save(data, self.path))
		self.assertEqual(settings.load(self.path), data)

	def test_fichier_abime(self):
		os.makedirs(os.path.dirname(self.path))
		with open(self.path, "w", encoding="utf-8") as handle:
			handle.write("{pas du json")
		self.assertEqual(settings.load(self.path), settings.DEFAULTS)

	def test_contenu_inattendu(self):
		os.makedirs(os.path.dirname(self.path))
		with open(self.path, "w", encoding="utf-8") as handle:
			json.dump([1, 2, 3], handle)
		self.assertEqual(settings.load(self.path), settings.DEFAULTS)

	def test_valeurs_invalides_ignorees(self):
		os.makedirs(os.path.dirname(self.path))
		bad = {
			"theme": "inconnu",
			"layout": "bizarre",
			"always_on_top": "oui",
			"overlay": "oui",
			"overlay_pos": [1],
			"window_pos": ["a", "b"],
		}
		with open(self.path, "w", encoding="utf-8") as handle:
			json.dump(bad, handle)
		self.assertEqual(settings.load(self.path), settings.DEFAULTS)

	def test_chemin_par_defaut(self):
		self.assertTrue(settings.settings_path().endswith("settings.json"))


if __name__ == "__main__":
	unittest.main()
