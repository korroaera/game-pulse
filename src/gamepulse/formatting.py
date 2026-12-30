"""Petites fonctions de mise en forme des textes (sans dependance a Qt)."""


def format_ram(megabytes: float) -> str:
	"""850 -> '850 Mo', 1536 -> '1.5 Go'."""
	if megabytes >= 1024:
		return "%.1f Go" % (megabytes / 1024.0)
	return "%d Mo" % round(megabytes)


def short_gpu_name(name: str) -> str:
	"""'NVIDIA GeForce GTX 1070' -> 'GTX 1070'."""
	name = (name or "").strip()
	for prefix in ("NVIDIA ", "GeForce "):
		if name.startswith(prefix):
			name = name[len(prefix):]
	return name
