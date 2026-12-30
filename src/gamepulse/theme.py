"""Themes de couleurs (style gamer) et feuille de style Qt."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Theme:
	key: str
	label: str
	bg: str       # fond de la fenetre (haut)
	bg2: str      # fond de la fenetre (bas)
	card: str     # fond des cartes
	border: str   # contours
	track: str    # fond des jauges (partie vide)
	text: str
	dim: str      # texte secondaire
	accent: str
	accent2: str
	low: str      # couleur d'une jauge peu chargee
	mid: str
	high: str     # couleur d'une jauge a fond
	cpu: str      # couleurs des courbes
	gpu: str
	ram: str


THEMES = {
	"cyber": Theme(
		key="cyber", label="Cyber",
		bg="#080a12", bg2="#0e1126", card="#11142a", border="#262d5a", track="#1b2040",
		text="#e8ecff", dim="#8d96c4",
		accent="#00e5ff", accent2="#ff2bd6",
		low="#00e5ff", mid="#b46bff", high="#ff2d55",
		cpu="#00e5ff", gpu="#ff2bd6", ram="#b6ff3b",
	),
	"toxic": Theme(
		key="toxic", label="Toxic",
		bg="#070d09", bg2="#0b170e", card="#0e1a12", border="#245230", track="#17281c",
		text="#e6ffe9", dim="#84b590",
		accent="#39ff14", accent2="#d4ff00",
		low="#39ff14", mid="#ffe600", high="#ff3b30",
		cpu="#39ff14", gpu="#ffe600", ram="#00e0b0",
	),
	"rage": Theme(
		key="rage", label="Rage",
		bg="#0e0709", bg2="#1a0b10", card="#1b0e12", border="#5a2630", track="#2a1418",
		text="#fff0ec", dim="#c99a92",
		accent="#ff3b3b", accent2="#ff9f1a",
		low="#ffb020", mid="#ff4d2d", high="#ff0a54",
		cpu="#ff9f1a", gpu="#ff3b3b", ram="#ffd60a",
	),
	"ocean": Theme(
		key="ocean", label="Ocean",
		bg="#060d14", bg2="#0a1a28", card="#0c1b2a", border="#1f4a6e", track="#14283a",
		text="#e6f4ff", dim="#8fb4d1",
		accent="#00b4ff", accent2="#00ffd5",
		low="#00b4ff", mid="#7b61ff", high="#ff4d8d",
		cpu="#00b4ff", gpu="#00ffd5", ram="#7b61ff",
	),
	"sunset": Theme(
		key="sunset", label="Sunset",
		bg="#120a14", bg2="#1f0d1c", card="#1c0f1e", border="#5a2a55", track="#2b1830",
		text="#fff1f6", dim="#d1a3bd",
		accent="#ff4d8d", accent2="#ffb347",
		low="#ffb347", mid="#ff4d8d", high="#ff1744",
		cpu="#ffb347", gpu="#ff4d8d", ram="#c77dff",
	),
	"gold": Theme(
		key="gold", label="Gold",
		bg="#0d0b06", bg2="#181308", card="#17130a", border="#5c4a1a", track="#261f0f",
		text="#fff8e6", dim="#c9b88a",
		accent="#ffc400", accent2="#ff8f00",
		low="#ffc400", mid="#ff8f00", high="#ff3d00",
		cpu="#ffc400", gpu="#ff8f00", ram="#fff176",
	),
}
DEFAULT_THEME = "cyber"


def theme_keys():
	return list(THEMES.keys())


def next_theme(key: str) -> str:
	keys = theme_keys()
	if key not in keys:
		return DEFAULT_THEME
	return keys[(keys.index(key) + 1) % len(keys)]


def hex_to_rgb(color: str):
	color = color.lstrip("#")
	return int(color[0:2], 16), int(color[2:4], 16), int(color[4:6], 16)


def rgb_to_hex(rgb) -> str:
	return "#%02x%02x%02x" % tuple(max(0, min(255, int(round(v)))) for v in rgb)


def lerp(color_a: str, color_b: str, t: float) -> str:
	t = max(0.0, min(1.0, t))
	a, b = hex_to_rgb(color_a), hex_to_rgb(color_b)
	return rgb_to_hex(tuple(a[i] + (b[i] - a[i]) * t for i in range(3)))


def rgba(color: str, alpha: float) -> str:
	"""Couleur au format Qt rgba(r,g,b,a) avec alpha entre 0 et 1."""
	r, g, b = hex_to_rgb(color)
	return "rgba(%d,%d,%d,%d)" % (r, g, b, round(255 * alpha))


def load_color(pct: float, theme: Theme) -> str:
	"""Couleur d'une jauge selon sa charge (0 a 100)."""
	pct = max(0.0, min(100.0, pct))
	if pct <= 40:
		return theme.low
	if pct <= 75:
		return lerp(theme.low, theme.mid, (pct - 40) / 35.0)
	return lerp(theme.mid, theme.high, (pct - 75) / 25.0)


def temp_color(temp_c: float, theme: Theme) -> str:
	"""Couleur d'une temperature : 40 degres = calme, 90 degres = danger."""
	return load_color((temp_c - 40.0) / 50.0 * 100.0, theme)


def luminance(color: str) -> float:
	def channel(v):
		v = v / 255.0
		if v <= 0.03928:
			return v / 12.92
		return ((v + 0.055) / 1.055) ** 2.4

	r, g, b = (channel(v) for v in hex_to_rgb(color))
	return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(color_a: str, color_b: str) -> float:
	"""Rapport de contraste (WCAG) entre deux couleurs : 4.5 ou plus = lisible."""
	la, lb = luminance(color_a), luminance(color_b)
	high, low = max(la, lb), min(la, lb)
	return (high + 0.05) / (low + 0.05)


_TEMPLATE = """
QWidget { color: %(text)s; font-size: 13px; }
QLabel { background: transparent; }
QLabel#chipTitle { color: %(dim)s; font-size: 11px; font-weight: 600; }
QLabel#chipValue { color: %(text)s; font-size: 17px; font-weight: 700; }
QLabel#cardTitle { color: %(dim)s; font-size: 12px; font-weight: 700; }
QLabel#diag { font-size: 14px; font-weight: 600; }
QLabel#status { color: %(dim)s; font-size: 12px; }
QLabel#version { color: %(dim)s; font-size: 11px; }
QPushButton {
background: transparent; border: 1px solid %(border)s; border-radius: 13px;
padding: 6px 14px; font-weight: 700; color: %(text)s;
}
QPushButton:hover { border-color: %(accent)s; background: %(accent_soft)s; }
QPushButton:pressed { background: %(accent_mid)s; }
QPushButton:checked { border-color: %(accent2)s; color: %(accent2)s; background: %(accent2_soft)s; }
QPushButton#recButton:checked { border-color: %(high)s; color: %(high)s; background: %(high_soft)s; }
QPushButton#winButton { border: none; border-radius: 12px; padding: 5px 11px; font-size: 14px; }
QPushButton#winButton:hover { background: %(accent_soft)s; }
QPushButton#closeButton { border: none; border-radius: 12px; padding: 5px 11px; font-size: 14px; }
QPushButton#closeButton:hover { background: %(high)s; color: #ffffff; }
QToolTip { background: %(card)s; color: %(text)s; border: 1px solid %(accent)s; padding: 4px; }
"""


def stylesheet(theme: Theme) -> str:
	t = theme
	values = {
		"text": t.text,
		"dim": t.dim,
		"border": t.border,
		"card": t.card,
		"accent": t.accent,
		"accent2": t.accent2,
		"high": t.high,
		"accent_soft": rgba(t.accent, 0.14),
		"accent_mid": rgba(t.accent, 0.28),
		"accent2_soft": rgba(t.accent2, 0.16),
		"high_soft": rgba(t.high, 0.18),
	}
	return _TEMPLATE % values
