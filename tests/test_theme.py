import re
import unittest

import helpers  # noqa: F401  (prepare le chemin vers src)
from gamepulse import theme


class ColorTests(unittest.TestCase):
	def test_lerp(self):
		self.assertEqual(theme.lerp("#000000", "#ffffff", 0.0), "#000000")
		self.assertEqual(theme.lerp("#000000", "#ffffff", 1.0), "#ffffff")
		self.assertEqual(theme.lerp("#000000", "#ffffff", 0.5), "#808080")
		self.assertEqual(theme.lerp("#000000", "#ffffff", 9), "#ffffff")

	def test_rgba(self):
		self.assertEqual(theme.rgba("#ff0000", 1.0), "rgba(255,0,0,255)")
		self.assertEqual(theme.rgba("#00ff00", 0.0), "rgba(0,255,0,0)")

	def test_couleur_de_charge(self):
		for t in theme.THEMES.values():
			self.assertEqual(theme.load_color(0, t), t.low)
			self.assertEqual(theme.load_color(40, t), t.low)
			self.assertEqual(theme.load_color(100, t), t.high)
			self.assertEqual(theme.load_color(-5, t), t.low)
			self.assertEqual(theme.load_color(500, t), t.high)
			for pct in range(0, 101, 5):
				self.assertRegex(theme.load_color(pct, t), r"^#[0-9a-f]{6}$")

	def test_couleur_de_temperature(self):
		t = theme.THEMES["cyber"]
		self.assertEqual(theme.temp_color(30, t), t.low)
		self.assertEqual(theme.temp_color(95, t), t.high)

	def test_contraste(self):
		self.assertAlmostEqual(theme.contrast("#000000", "#ffffff"), 21.0, places=1)
		self.assertAlmostEqual(theme.contrast("#777777", "#777777"), 1.0, places=2)


class ThemeTests(unittest.TestCase):
	def test_trois_themes(self):
		self.assertEqual(theme.theme_keys(), ["cyber", "toxic", "rage", "ocean", "sunset", "gold"])
		self.assertIn(theme.DEFAULT_THEME, theme.THEMES)

	def test_rotation(self):
		self.assertEqual(theme.next_theme("cyber"), "toxic")
		self.assertEqual(theme.next_theme("rage"), "ocean")
		self.assertEqual(theme.next_theme("gold"), "cyber")
		self.assertEqual(theme.next_theme("inconnu"), theme.DEFAULT_THEME)

	def test_couleurs_valides(self):
		for t in theme.THEMES.values():
			for name in ("bg", "bg2", "card", "border", "track", "text", "dim", "accent", "accent2",
						"low", "mid", "high", "cpu", "gpu", "ram"):
				self.assertRegex(getattr(t, name), r"^#[0-9a-f]{6}$", "%s.%s" % (t.key, name))

	def test_textes_lisibles(self):
		for t in theme.THEMES.values():
			self.assertGreaterEqual(theme.contrast(t.text, t.card), 4.5, t.key)
			self.assertGreaterEqual(theme.contrast(t.dim, t.card), 4.5, t.key)
			self.assertGreaterEqual(theme.contrast(t.text, t.bg), 4.5, t.key)

	def test_feuille_de_style_complete(self):
		for t in theme.THEMES.values():
			sheet = theme.stylesheet(t)
			self.assertNotIn("%(", sheet)
			self.assertIn(t.accent, sheet)
			self.assertIsNone(re.search(r"%\(\w+\)", sheet))


if __name__ == "__main__":
	unittest.main()
