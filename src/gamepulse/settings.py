"""Reglages de l'utilisateur, sauvegardes dans %APPDATA%\\GamePulse\\settings.json."""

import json
import os
from typing import Optional

from .layouts import DEFAULT_LAYOUT, LAYOUTS
from .theme import DEFAULT_THEME, THEMES

DEFAULTS = {
	"theme": DEFAULT_THEME,
	"layout": DEFAULT_LAYOUT,
	"always_on_top": False,
	"overlay": False,
	"overlay_pos": None,  # [x, y]
	"window_pos": None,   # [x, y]
}


def settings_path() -> str:
	base = os.environ.get("APPDATA") or os.path.expanduser("~")
	return os.path.join(base, "GamePulse", "settings.json")


def _valid_pos(value) -> bool:
	if not isinstance(value, list) or len(value) != 2:
		return False
	return all(isinstance(v, int) and not isinstance(v, bool) for v in value)


def load(path: Optional[str] = None) -> dict:
	"""Charge les reglages ; un fichier absent ou abime donne les valeurs par defaut."""
	data = dict(DEFAULTS)
	try:
		with open(path or settings_path(), "r", encoding="utf-8") as handle:
			stored = json.load(handle)
	except (OSError, ValueError):
		return data
	if not isinstance(stored, dict):
		return data
	if stored.get("theme") in THEMES:
		data["theme"] = stored["theme"]
	if stored.get("layout") in LAYOUTS:
		data["layout"] = stored["layout"]
	for key in ("overlay", "always_on_top"):
		if isinstance(stored.get(key), bool):
			data[key] = stored[key]
	for key in ("overlay_pos", "window_pos"):
		if _valid_pos(stored.get(key)):
			data[key] = stored[key]
	return data


def save(data: dict, path: Optional[str] = None) -> bool:
	"""Sauvegarde les reglages. Renvoie False si l'ecriture est impossible."""
	target = path or settings_path()
	temp = target + ".tmp"
	try:
		os.makedirs(os.path.dirname(target), exist_ok=True)
		with open(temp, "w", encoding="utf-8") as handle:
			json.dump(data, handle, indent=2)
		os.replace(temp, target)
	except OSError:
		return False
	return True
