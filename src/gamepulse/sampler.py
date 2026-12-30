"""Mesure en arriere-plan, sans jamais bloquer la fenetre.

Les mesures rapides (processeur, memoire, disque, reseau) sont prises 2 fois par seconde.
La carte graphique (nvidia-smi, plus lent) et le classement des processus (plus lourd)
tournent chacun dans leur propre tache : ils ne ralentissent plus l'affichage.
"""

import threading
import time

from PySide6.QtCore import QThread, Signal

from .sensors import Collector, read_gpu

REFRESH_SECONDS = 0.5
HISTORY_SECONDS = 120


class _Latest(threading.Thread):
	"""Appelle une fonction lente en boucle et garde son dernier resultat."""

	def __init__(self, function, pause, stop_event):
		super().__init__(daemon=True)
		self._function = function
		self._pause = pause
		self._stop_event = stop_event
		self._lock = threading.Lock()
		self._value = None
		self._fresh = False

	def run(self):
		while not self._stop_event.is_set():
			try:
				result = self._function()
			except Exception:
				result = None
			with self._lock:
				self._value = result
				self._fresh = True
			self._stop_event.wait(self._pause)

	def latest(self):
		with self._lock:
			return self._value

	def take_fresh(self):
		"""Renvoie le resultat s'il est nouveau depuis le dernier appel, sinon None."""
		with self._lock:
			if not self._fresh:
				return None
			self._fresh = False
			return self._value


class SamplerThread(QThread):
	sample = Signal(object)

	def __init__(self, interval: float = REFRESH_SECONDS, parent=None):
		super().__init__(parent)
		self.interval = interval
		self._stop_event = threading.Event()

	def run(self):
		collector = Collector()
		stop = self._stop_event
		workers = []
		gpu_worker = None
		if collector.has_gpu:
			exe = collector.nvidia_smi
			gpu_worker = _Latest(lambda: read_gpu(exe), 0.15, stop)
			workers.append(gpu_worker)
		proc_worker = _Latest(collector.top_processes, 1.5, stop)
		workers.append(proc_worker)
		for worker in workers:
			worker.start()

		while not stop.is_set():
			started = time.monotonic()
			try:
				data = collector.fast_sample()
			except Exception:
				data = None
			if data is not None:
				if gpu_worker is not None:
					data.gpu = gpu_worker.latest()
				data.top = proc_worker.take_fresh()
				self.sample.emit(data)
			stop.wait(max(0.05, self.interval - (time.monotonic() - started)))

		for worker in workers:
			worker.join(2.0)

	def stop(self):
		self._stop_event.set()
		self.wait(5000)
