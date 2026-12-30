"""Historique court pour les courbes et enregistrement des sessions en CSV."""

import csv
import os
import time
from collections import deque
from dataclasses import dataclass, field
from datetime import datetime
from typing import Dict, Optional

SERIES = ("cpu", "gpu", "ram", "vram", "temp")

COLUMNS = (
	"heure",
	"cpu_pct",
	"ram_pct",
	"gpu_pct",
	"gpu_temp_c",
	"vram_mo",
	"gpu_watts",
	"gpu_mhz",
	"ventilo_pct",
	"disque_lecture_mo_s",
	"disque_ecriture_mo_s",
	"reseau_recu_ko_s",
	"reseau_envoye_ko_s",
)


def _or_zero(value) -> float:
	return 0.0 if value is None else float(value)


class History:
	"""Garde les dernieres mesures (par defaut 120 = 2 minutes) pour les courbes."""

	def __init__(self, size: int = 120):
		self.size = size
		self._data = {name: deque(maxlen=size) for name in SERIES}

	def push(self, sample) -> None:
		gpu = sample.gpu
		self._data["cpu"].append(float(sample.cpu_pct))
		self._data["ram"].append(float(sample.ram_pct))
		self._data["gpu"].append(_or_zero(gpu.load_pct if gpu else None))
		self._data["vram"].append(_or_zero(gpu.vram_pct if gpu else None))
		self._data["temp"].append(_or_zero(gpu.temp_c if gpu else None))

	def values(self, name: str):
		return list(self._data[name])

	def __len__(self) -> int:
		return len(self._data["cpu"])


def _round(value: Optional[float], digits: int = 1):
	if value is None:
		return None
	return round(value, digits)


def sample_to_row(sample) -> list:
	gpu = sample.gpu
	stamp = datetime.fromtimestamp(sample.timestamp).strftime("%Y-%m-%d %H:%M:%S")
	return [
		stamp,
		_round(sample.cpu_pct),
		_round(sample.ram_pct),
		_round(gpu.load_pct) if gpu else None,
		_round(gpu.temp_c) if gpu else None,
		_round(gpu.vram_used_mb, 0) if gpu else None,
		_round(gpu.power_w) if gpu else None,
		_round(gpu.clock_mhz, 0) if gpu else None,
		_round(gpu.fan_pct, 0) if gpu else None,
		_round(sample.disk_read_bps / 1048576.0, 2),
		_round(sample.disk_write_bps / 1048576.0, 2),
		_round(sample.net_down_bps / 1024.0),
		_round(sample.net_up_bps / 1024.0),
	]


@dataclass
class RunningStat:
	count: int = 0
	total: float = 0.0
	minimum: float = 0.0
	maximum: float = 0.0

	def add(self, value: float) -> None:
		if self.count == 0:
			self.minimum = self.maximum = value
		else:
			self.minimum = min(self.minimum, value)
			self.maximum = max(self.maximum, value)
		self.count += 1
		self.total += value

	@property
	def average(self) -> float:
		return self.total / self.count if self.count else 0.0


@dataclass
class Summary:
	path: str
	duration_s: float
	rows: int
	stats: Dict[str, RunningStat] = field(default_factory=dict)


def default_record_folder() -> str:
	return os.path.join(os.path.expanduser("~"), "Documents", "GamePulse")


def format_duration(seconds: float) -> str:
	seconds = int(round(seconds))
	minutes, secs = divmod(seconds, 60)
	hours, minutes = divmod(minutes, 60)
	if hours:
		return "%d h %02d min" % (hours, minutes)
	if minutes:
		return "%d min %02d s" % (minutes, secs)
	return "%d s" % secs


def describe(summary: Summary) -> str:
	"""Resume d'une session en une phrase, pour la barre d'etat."""
	text = "Session de %s enregistrée" % format_duration(summary.duration_s)
	details = []
	cpu = summary.stats.get("cpu_pct")
	gpu = summary.stats.get("gpu_pct")
	temp = summary.stats.get("gpu_temp_c")
	if cpu is not None and cpu.count:
		details.append("CPU moy. %.0f %% (max %.0f %%)" % (cpu.average, cpu.maximum))
	if gpu is not None and gpu.count:
		details.append("GPU moy. %.0f %% (max %.0f %%)" % (gpu.average, gpu.maximum))
	if temp is not None and temp.count:
		details.append("température GPU max %.0f °C" % temp.maximum)
	if details:
		text += " : " + ", ".join(details)
	return text + "."


class CsvRecorder:
	"""Ecrit une mesure par seconde dans un fichier CSV pendant une session de jeu."""

	def __init__(self, folder: Optional[str] = None):
		self.folder = folder or default_record_folder()
		self.path: Optional[str] = None
		self._file = None
		self._writer = None
		self._started = 0.0
		self._rows = 0
		self._stats: Dict[str, RunningStat] = {}

	@property
	def recording(self) -> bool:
		return self._file is not None

	@property
	def elapsed(self) -> float:
		if not self.recording:
			return 0.0
		return time.monotonic() - self._started

	def start(self) -> str:
		os.makedirs(self.folder, exist_ok=True)
		name = datetime.now().strftime("session_%Y%m%d_%H%M%S.csv")
		self.path = os.path.join(self.folder, name)
		self._file = open(self.path, "w", newline="", encoding="utf-8")
		self._writer = csv.writer(self._file)
		self._writer.writerow(COLUMNS)
		self._file.flush()
		self._started = time.monotonic()
		self._rows = 0
		self._stats = {column: RunningStat() for column in COLUMNS[1:]}
		return self.path

	def write(self, sample) -> None:
		if not self.recording:
			return
		row = sample_to_row(sample)
		self._writer.writerow(["" if value is None else value for value in row])
		self._file.flush()
		self._rows += 1
		for column, value in zip(COLUMNS[1:], row[1:]):
			if value is not None:
				self._stats[column].add(float(value))

	def stop(self) -> Optional[Summary]:
		if not self.recording:
			return None
		duration = self.elapsed
		self._file.close()
		self._file = None
		self._writer = None
		return Summary(self.path, duration, self._rows, self._stats)
