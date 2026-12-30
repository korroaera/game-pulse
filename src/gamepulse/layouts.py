"""Dispositions (facades) de la fenetre principale."""

from dataclasses import dataclass


@dataclass(frozen=True)
class LayoutInfo:
	key: str
	label: str
	size: tuple      # taille de la fenetre quand on choisit cette vue
	min_size: tuple  # taille minimale


LAYOUTS = {
	"classic": LayoutInfo("classic", "Classique", (1060, 720), (960, 660)),
	"compact": LayoutInfo("compact", "Compact", (1060, 600), (900, 570)),
	"cockpit": LayoutInfo("cockpit", "Cockpit", (1100, 790), (1040, 770)),
}
DEFAULT_LAYOUT = "classic"


def layout_keys():
	return list(LAYOUTS.keys())


def next_layout(key: str) -> str:
	keys = layout_keys()
	if key not in keys:
		return DEFAULT_LAYOUT
	return keys[(keys.index(key) + 1) % len(keys)]
