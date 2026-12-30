import unittest

import helpers  # noqa: F401  (prepare le chemin vers src)
from gamepulse import layouts


class LayoutTests(unittest.TestCase):
	def test_trois_vues(self):
		self.assertEqual(layouts.layout_keys(), ["classic", "compact", "cockpit"])
		self.assertIn(layouts.DEFAULT_LAYOUT, layouts.LAYOUTS)

	def test_rotation(self):
		self.assertEqual(layouts.next_layout("classic"), "compact")
		self.assertEqual(layouts.next_layout("cockpit"), "classic")
		self.assertEqual(layouts.next_layout("inconnue"), layouts.DEFAULT_LAYOUT)

	def test_tailles_coherentes(self):
		for info in layouts.LAYOUTS.values():
			self.assertGreaterEqual(info.size[0], info.min_size[0], info.key)
			self.assertGreaterEqual(info.size[1], info.min_size[1], info.key)
			self.assertTrue(info.label)


if __name__ == "__main__":
	unittest.main()
