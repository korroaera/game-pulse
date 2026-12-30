"""Lecture des capteurs : processeur, memoire, disque, reseau, carte graphique NVIDIA.

Ce module ne depend pas de l'interface : il peut etre teste seul.
Rien n'est ecrit sur le disque et rien n'est envoye sur internet.
"""

import math
import os
import shutil
import subprocess
import time
from dataclasses import dataclass, field
from typing import List, Optional

import psutil

# Champs demandes a nvidia-smi (outil installe avec les pilotes NVIDIA).
GPU_QUERY = (
	"name",
	"temperature.gpu",
	"utilization.gpu",
	"memory.used",
	"memory.total",
	"power.draw",
	"clocks.gr",
	"fan.speed",
)
_NO_WINDOW = 0x08000000  # CREATE_NO_WINDOW : pas de fenetre noire qui clignote


@dataclass
class GpuInfo:
	name: str = ""
	temp_c: Optional[float] = None
	load_pct: Optional[float] = None
	vram_used_mb: Optional[float] = None
	vram_total_mb: Optional[float] = None
	power_w: Optional[float] = None
	clock_mhz: Optional[float] = None
	fan_pct: Optional[float] = None

	@property
	def vram_pct(self) -> Optional[float]:
		if self.vram_used_mb is None or not self.vram_total_mb:
			return None
		return 100.0 * self.vram_used_mb / self.vram_total_mb


@dataclass
class ProcInfo:
	name: str
	cpu_pct: float
	ram_mb: float
	count: int = 1

	@property
	def label(self) -> str:
		if self.count > 1:
			return "%s (%d)" % (self.name, self.count)
		return self.name


@dataclass
class Sample:
	timestamp: float = field(default_factory=time.time)
	cpu_pct: float = 0.0
	cpu_ghz: Optional[float] = None
	ram_pct: float = 0.0
	ram_used_gb: float = 0.0
	ram_total_gb: float = 0.0
	disk_read_bps: float = 0.0
	disk_write_bps: float = 0.0
	net_down_bps: float = 0.0
	net_up_bps: float = 0.0
	gpu: Optional[GpuInfo] = None
	top: Optional[List[ProcInfo]] = None  # None = pas recalcule a ce tour


def to_float(text) -> Optional[float]:
	"""Convertit un texte en nombre ; renvoie None pour '[N/A]', vide, nan..."""
	try:
		value = float(str(text).strip())
	except ValueError:
		return None
	if not math.isfinite(value):
		return None
	return value


def parse_nvidia_smi(output: str) -> Optional[GpuInfo]:
	"""Lit la sortie CSV (sans en-tete, sans unites) de nvidia-smi."""
	for line in (output or "").splitlines():
		parts = [p.strip() for p in line.split(",")]
		if len(parts) < len(GPU_QUERY):
			continue
		extra = len(parts) - (len(GPU_QUERY) - 1)
		name = ", ".join(parts[:extra])
		rest = parts[extra:]
		return GpuInfo(
			name=name,
			temp_c=to_float(rest[0]),
			load_pct=to_float(rest[1]),
			vram_used_mb=to_float(rest[2]),
			vram_total_mb=to_float(rest[3]),
			power_w=to_float(rest[4]),
			clock_mhz=to_float(rest[5]),
			fan_pct=to_float(rest[6]),
		)
	return None


def find_nvidia_smi() -> Optional[str]:
	found = shutil.which("nvidia-smi")
	if found:
		return found
	system_root = os.environ.get("SystemRoot", r"C:\Windows")
	program_files = os.environ.get("ProgramFiles", r"C:\Program Files")
	candidates = [
		os.path.join(system_root, "System32", "nvidia-smi.exe"),
		os.path.join(program_files, "NVIDIA Corporation", "NVSMI", "nvidia-smi.exe"),
	]
	for path in candidates:
		if os.path.isfile(path):
			return path
	return None


def read_gpu(exe: str, timeout: float = 4.0) -> Optional[GpuInfo]:
	command = [exe, "--query-gpu=" + ",".join(GPU_QUERY), "--format=csv,noheader,nounits"]
	flags = _NO_WINDOW if os.name == "nt" else 0
	try:
		result = subprocess.run(
			command, capture_output=True, text=True, timeout=timeout, creationflags=flags
		)
	except (OSError, subprocess.SubprocessError):
		return None
	if result.returncode != 0:
		return None
	return parse_nvidia_smi(result.stdout)


def rate(previous: float, current: float, seconds: float) -> float:
	"""Debit par seconde entre deux compteurs (jamais negatif)."""
	if seconds <= 0:
		return 0.0
	return max(0.0, (current - previous) / seconds)


def clean_name(name) -> str:
	name = (name or "?").strip()
	if name.lower().endswith(".exe"):
		name = name[:-4]
	return name or "?"


def aggregate_processes(rows, count: int = 6) -> List[ProcInfo]:
	"""Regroupe les processus du meme nom (ex. 12 fois chrome) et garde les plus gourmands.

	rows : liste de (nom, cpu_pct, ram_mb).
	"""
	groups = {}
	for name, cpu, ram in rows:
		key = clean_name(name)
		item = groups.get(key)
		if item is None:
			groups[key] = ProcInfo(key, cpu, ram, 1)
		else:
			item.cpu_pct += cpu
			item.ram_mb += ram
			item.count += 1
	ranked = sorted(groups.values(), key=lambda p: (p.cpu_pct, p.ram_mb), reverse=True)
	return ranked[:count]


def diagnose(sample: Sample) -> List[str]:
	"""Explique en francais ce qui limite probablement les performances."""
	notes = []
	gpu = sample.gpu
	gpu_load = None
	if gpu is not None and gpu.load_pct is not None:
		gpu_load = gpu.load_pct
	if gpu_load is not None and gpu_load >= 95:
		notes.append("Carte graphique à fond : c'est elle qui limite les FPS.")
	if sample.cpu_pct >= 90 and (gpu_load is None or gpu_load < 80):
		notes.append("Processeur saturé : il freine la carte graphique (goulot d'étranglement).")
	if sample.ram_pct >= 90:
		notes.append("Mémoire presque pleine : ferme des programmes.")
	if gpu is not None and gpu.vram_pct is not None and gpu.vram_pct >= 92:
		notes.append("Mémoire vidéo presque pleine : baisse la qualité des textures.")
	if gpu is not None and gpu.temp_c is not None and gpu.temp_c >= 83:
		notes.append("Carte graphique très chaude (%d °C) : vérifie la ventilation." % gpu.temp_c)
	return notes


def format_rate(bytes_per_s: float) -> str:
	units = ("o/s", "Ko/s", "Mo/s", "Go/s")
	value = float(bytes_per_s)
	for index, unit in enumerate(units):
		if value < 1024 or index == len(units) - 1:
			if index == 0:
				return "%.0f %s" % (value, unit)
			return "%.1f %s" % (value, unit)
		value /= 1024.0
	return "0 o/s"


def _safe(function):
	try:
		return function()
	except Exception:
		return None


class Collector:
	"""Prend une mesure complete a chaque appel de collect()."""

	def __init__(self):
		self.cpu_count = psutil.cpu_count(logical=True) or 1
		self.nvidia_smi = find_nvidia_smi()
		psutil.cpu_percent(None)  # amorce : la 1re valeur est toujours 0
		self._last_time = time.monotonic()
		self._disk = _safe(psutil.disk_io_counters)
		self._net = _safe(psutil.net_io_counters)

	@property
	def has_gpu(self) -> bool:
		return self.nvidia_smi is not None

	def top_processes(self, count: int = 6) -> List[ProcInfo]:
		rows = []
		for proc in psutil.process_iter(["pid", "name"]):
			try:
				if proc.info.get("pid") == 0:
					continue
				cpu = proc.cpu_percent(None) / self.cpu_count
				ram = proc.memory_info().rss / 1048576.0
			except (psutil.NoSuchProcess, psutil.AccessDenied, psutil.ZombieProcess):
				continue
			rows.append((proc.info.get("name"), cpu, ram))
		return aggregate_processes(rows, count)

	def fast_sample(self) -> Sample:
		"""Mesures rapides : processeur, memoire, disque, reseau (sans carte graphique ni processus)."""
		now = time.monotonic()
		seconds = max(now - self._last_time, 0.001)
		self._last_time = now

		cpu = psutil.cpu_percent(None)
		freq = _safe(psutil.cpu_freq)
		memory = psutil.virtual_memory()
		disk = _safe(psutil.disk_io_counters)
		net = _safe(psutil.net_io_counters)

		sample = Sample(
			cpu_pct=float(cpu),
			cpu_ghz=(freq.current / 1000.0) if freq and freq.current else None,
			ram_pct=float(memory.percent),
			ram_used_gb=(memory.total - memory.available) / 1073741824.0,
			ram_total_gb=memory.total / 1073741824.0,
		)
		if disk is not None and self._disk is not None:
			sample.disk_read_bps = rate(self._disk.read_bytes, disk.read_bytes, seconds)
			sample.disk_write_bps = rate(self._disk.write_bytes, disk.write_bytes, seconds)
		if net is not None and self._net is not None:
			sample.net_down_bps = rate(self._net.bytes_recv, net.bytes_recv, seconds)
			sample.net_up_bps = rate(self._net.bytes_sent, net.bytes_sent, seconds)
		self._disk, self._net = disk, net
		return sample

	def collect(self, with_processes: bool = True) -> Sample:
		"""Mesure complete (plus lente : interroge aussi la carte graphique)."""
		sample = self.fast_sample()
		if self.nvidia_smi:
			sample.gpu = read_gpu(self.nvidia_smi)
		if with_processes:
			sample.top = _safe(self.top_processes) or []
		return sample
