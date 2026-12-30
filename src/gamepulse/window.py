"""Fenetre principale (style gamer), barre de titre et overlay."""

import os

from PySide6.QtCore import QRectF, Qt, Signal
from PySide6.QtGui import QBrush, QColor, QGuiApplication, QLinearGradient, QPainter, QPen
from PySide6.QtWidgets import (
	QGraphicsDropShadowEffect,
	QGridLayout,
	QHBoxLayout,
	QLabel,
	QPushButton,
	QVBoxLayout,
	QWidget,
)

from . import APP_NAME, __version__
from . import settings as settings_store
from .formatting import short_gpu_name
from .history import CsvRecorder, History, describe, format_duration
from .layouts import DEFAULT_LAYOUT, LAYOUTS, next_layout
from .sampler import HISTORY_SECONDS, REFRESH_SECONDS, SamplerThread
from .sensors import diagnose, format_rate
from .theme import DEFAULT_THEME, THEMES, load_color, next_theme, stylesheet, temp_color
from .widgets import Card, GaugeWidget, GraphWidget, ProcessList, StatChip, make_font, qcolor

RECORD_EVERY_SECONDS = 1.0


class TitleBar(QWidget):
	"""Logo, boutons et zone pour deplacer la fenetre (elle n'a pas de bordure Windows)."""

	def __init__(self, parent=None):
		super().__init__(parent)
		layout = QHBoxLayout(self)
		layout.setContentsMargins(4, 0, 0, 0)
		layout.setSpacing(8)
		self.logo = QLabel("GAME PULSE")
		self.logo.setFont(make_font(24, True, 3.0))
		self.shadow = QGraphicsDropShadowEffect(self.logo)
		self.shadow.setBlurRadius(28)
		self.shadow.setOffset(0, 0)
		self.logo.setGraphicsEffect(self.shadow)
		self.version = QLabel("v" + __version__)
		self.version.setObjectName("version")
		self.theme_button = QPushButton()
		self.theme_button.setToolTip("Change les couleurs")
		self.layout_button = QPushButton()
		self.layout_button.setToolTip("Change la fa\u00e7ade : Classique, Compact ou Cockpit")
		self.pin_button = QPushButton("\u00c9PINGLER")
		self.pin_button.setCheckable(True)
		self.pin_button.setToolTip("Garde cette fen\u00eatre au premier plan, au-dessus des autres")
		self.overlay_button = QPushButton("OVERLAY")
		self.overlay_button.setCheckable(True)
		self.overlay_button.setToolTip("Petit affichage transparent qui reste au-dessus du jeu")
		self.rec_button = QPushButton("\u25cf REC")
		self.rec_button.setObjectName("recButton")
		self.rec_button.setCheckable(True)
		self.rec_button.setToolTip("Enregistre les mesures dans un fichier CSV")
		self.min_button = QPushButton("\u2014")
		self.min_button.setObjectName("winButton")
		self.close_button = QPushButton("\u2715")
		self.close_button.setObjectName("closeButton")
		layout.addWidget(self.logo)
		layout.addWidget(self.version, 0, Qt.AlignmentFlag.AlignBottom)
		layout.addStretch(1)
		buttons = (
			self.theme_button,
			self.layout_button,
			self.pin_button,
			self.overlay_button,
			self.rec_button,
			self.min_button,
			self.close_button,
		)
		for button in buttons:
			button.setCursor(Qt.CursorShape.PointingHandCursor)
			layout.addWidget(button)

	def set_theme(self, theme) -> None:
		self.logo.setStyleSheet("color: %s; font-size: 24px; font-weight: 800;" % theme.accent)
		self.shadow.setColor(QColor(theme.accent))
		self.theme_button.setText("TH\u00c8ME \u00b7 %s" % theme.label.upper())

	def set_layout_label(self, label: str) -> None:
		self.layout_button.setText("VUE \u00b7 %s" % label.upper())

	def mousePressEvent(self, event):
		if event.button() == Qt.MouseButton.LeftButton:
			handle = self.window().windowHandle()
			if handle is not None:
				handle.startSystemMove()
		super().mousePressEvent(event)


class OverlayWindow(QWidget):
	"""Petite fenetre transparente toujours au premier plan (a deplacer a la souris).

	Double-clic pour la fermer. Elle s'affiche au-dessus des jeux en fenetre ou
	plein ecran fenetre ; pas au-dessus du plein ecran exclusif.
	"""

	closed = Signal()

	def __init__(self, theme=None):
		super().__init__()
		self.setWindowFlags(
			Qt.WindowType.FramelessWindowHint | Qt.WindowType.WindowStaysOnTopHint | Qt.WindowType.Tool
		)
		self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
		self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
		self.theme = theme or THEMES[DEFAULT_THEME]
		self.rows = [("CPU", "--", None), ("GPU", "--", None), ("RAM", "--", None), ("VRAM", "--", None)]
		self.resize(210, 128)

	def set_theme(self, theme) -> None:
		self.theme = theme
		self.update()

	def update_sample(self, sample) -> None:
		gpu = sample.gpu
		theme = self.theme
		gpu_text, gpu_color = "N/A", None
		if gpu is not None and gpu.load_pct is not None:
			gpu_text = "%d%%" % round(gpu.load_pct)
			gpu_color = load_color(gpu.load_pct, theme)
			if gpu.temp_c is not None:
				gpu_text += "  %d\u00b0C" % round(gpu.temp_c)
				if gpu.load_pct < 90:
					gpu_color = temp_color(gpu.temp_c, theme)
		vram_text, vram_color = "N/A", None
		if gpu is not None and gpu.vram_pct is not None:
			vram_text = "%d%%" % round(gpu.vram_pct)
			vram_color = load_color(gpu.vram_pct, theme)
		self.rows = [
			("CPU", "%d%%" % round(sample.cpu_pct), load_color(sample.cpu_pct, theme)),
			("GPU", gpu_text, gpu_color),
			("RAM", "%d%%" % round(sample.ram_pct), load_color(sample.ram_pct, theme)),
			("VRAM", vram_text, vram_color),
		]
		self.update()

	def paintEvent(self, event):
		painter = QPainter(self)
		painter.setRenderHint(QPainter.RenderHint.Antialiasing)
		rect = QRectF(self.rect()).adjusted(1, 1, -1, -1)
		painter.setPen(QPen(qcolor(self.theme.accent, 120), 1.5))
		painter.setBrush(qcolor(self.theme.bg, 215))
		painter.drawRoundedRect(rect, 16, 16)
		row_height = (self.height() - 20) / float(len(self.rows))
		align_left = Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter
		align_right = Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter
		for index, (label, text, color) in enumerate(self.rows):
			y = 10 + index * row_height
			painter.setFont(make_font(13, True, 1.2))
			painter.setPen(qcolor(self.theme.dim))
			painter.drawText(QRectF(16, y, 70, row_height), align_left, label)
			painter.setFont(make_font(16, True))
			painter.setPen(qcolor(color or self.theme.dim))
			painter.drawText(QRectF(80, y, self.width() - 96, row_height), align_right, text)
		painter.end()

	def mousePressEvent(self, event):
		if event.button() == Qt.MouseButton.LeftButton:
			handle = self.windowHandle()
			if handle is not None:
				handle.startSystemMove()

	def mouseDoubleClickEvent(self, event):
		self.hide()
		self.closed.emit()


class MainWindow(QWidget):
	def __init__(self, settings=None, start_sampler=True, persist=True, record_folder=None):
		super().__init__()
		self.setWindowFlags(Qt.WindowType.FramelessWindowHint | Qt.WindowType.Window)
		self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
		self.setWindowTitle(APP_NAME)

		self.settings = dict(settings_store.DEFAULTS)
		if settings:
			self.settings.update(settings)
		self.persist = persist
		self.theme = THEMES.get(self.settings["theme"], THEMES[DEFAULT_THEME])
		self.layout_key = self.settings.get("layout")
		if self.layout_key not in LAYOUTS:
			self.layout_key = DEFAULT_LAYOUT
		self.history = History(int(HISTORY_SECONDS / REFRESH_SECONDS))
		self.recorder = CsvRecorder(record_folder)
		self.samples_received = 0
		self.last_sample = None
		self.sampler = None
		self._cards = []
		self._overlay_placed = False
		self._last_record = 0.0

		self._build_ui()
		self.overlay = OverlayWindow(self.theme)
		self.overlay.closed.connect(self._overlay_closed)
		self.apply_theme(self.theme.key)
		self.apply_layout(self.layout_key)
		self._restore_position()
		if self.settings.get("always_on_top"):
			self.title_bar.pin_button.setChecked(True)
		if self.settings.get("overlay"):
			self.title_bar.overlay_button.setChecked(True)
		if start_sampler:
			self.sampler = SamplerThread(REFRESH_SECONDS, self)
			self.sampler.sample.connect(self.apply_sample)
			self.sampler.start()

	# ----- construction -----

	def _make_card(self, radius=20):
		card = Card(self.theme, radius)
		self._cards.append(card)
		return card

	def _build_ui(self):
		self.root = QVBoxLayout(self)
		self.root.setContentsMargins(22, 16, 22, 16)
		self.root.setSpacing(12)

		self.title_bar = TitleBar()
		self.root.addWidget(self.title_bar)
		self.body = QWidget()
		self.root.addWidget(self.body, 1)

		self.gauge_cpu = GaugeWidget("CPU", theme=self.theme)
		self.gauge_gpu = GaugeWidget("GPU", theme=self.theme)
		self.gauge_ram = GaugeWidget("RAM", theme=self.theme)
		self.gauge_vram = GaugeWidget("VRAM", theme=self.theme)
		self.gauge_temp = GaugeWidget("TEMP GPU", unit="\u00b0C", kind="temp", theme=self.theme)
		self.gauges = [self.gauge_cpu, self.gauge_gpu, self.gauge_ram, self.gauge_vram, self.gauge_temp]
		self.gauge_cards = []
		for gauge in self.gauges:
			card = self._make_card(22)
			inner = QVBoxLayout(card)
			inner.setContentsMargins(6, 6, 6, 6)
			inner.addWidget(gauge)
			self.gauge_cards.append(card)

		self.graph_card = self._make_card(22)
		graph_layout = QVBoxLayout(self.graph_card)
		graph_layout.setContentsMargins(14, 10, 14, 8)
		graph_title = QLabel("LES 2 DERNI\u00c8RES MINUTES")
		graph_title.setObjectName("cardTitle")
		self.graph = GraphWidget(
			[("cpu", "CPU", "cpu"), ("gpu", "GPU", "gpu"), ("ram", "RAM", "ram")],
			size=self.history.size,
			theme=self.theme,
		)
		graph_layout.addWidget(graph_title)
		graph_layout.addWidget(self.graph, 1)

		self.proc_card = self._make_card(22)
		proc_layout = QVBoxLayout(self.proc_card)
		proc_layout.setContentsMargins(14, 10, 14, 10)
		proc_title = QLabel("TOP PROCESSUS (CPU)")
		proc_title.setObjectName("cardTitle")
		self.process_list = ProcessList(self.theme)
		proc_layout.addWidget(proc_title)
		proc_layout.addWidget(self.process_list, 1)

		self.chips = {}
		self.chip_list = []
		specs = (
			("power", "PUISSANCE GPU"),
			("clock", "FR\u00c9Q. GPU"),
			("fan", "VENTILATEUR"),
			("cpu_ghz", "FR\u00c9Q. CPU"),
			("disk", "DISQUE"),
			("net_down", "R\u00c9SEAU \u2193"),
			("net_up", "R\u00c9SEAU \u2191"),
		)
		for key, title in specs:
			chip = StatChip(title, self.theme)
			self._cards.append(chip)
			self.chips[key] = chip
			self.chip_list.append(chip)

		self.bar = self._make_card(16)
		bar_layout = QHBoxLayout(self.bar)
		bar_layout.setContentsMargins(16, 10, 12, 10)
		self.diag_label = QLabel("En attente des mesures\u2026")
		self.diag_label.setObjectName("diag")
		self.diag_label.setWordWrap(True)
		self.status_label = QLabel("")
		self.status_label.setObjectName("status")
		self.status_label.setWordWrap(True)
		self.folder_button = QPushButton("SESSIONS")
		self.folder_button.setCursor(Qt.CursorShape.PointingHandCursor)
		self.folder_button.setToolTip("Ouvre le dossier des enregistrements")
		bar_layout.addWidget(self.diag_label, 3)
		bar_layout.addWidget(self.status_label, 2)
		bar_layout.addWidget(self.folder_button)
		self.root.addWidget(self.bar)

		tb = self.title_bar
		tb.theme_button.clicked.connect(self.cycle_theme)
		tb.layout_button.clicked.connect(self.cycle_layout)
		tb.pin_button.toggled.connect(self.set_always_on_top)
		tb.overlay_button.toggled.connect(self.set_overlay_visible)
		tb.rec_button.toggled.connect(self.toggle_recording)
		tb.min_button.clicked.connect(self.showMinimized)
		tb.close_button.clicked.connect(self.close)
		self.folder_button.clicked.connect(self.open_folder)

	# ----- dispositions -----

	def apply_layout(self, key):
		"""Range les memes cartes autrement : Classique, Compact ou Cockpit."""
		if key not in LAYOUTS:
			key = DEFAULT_LAYOUT
		self.layout_key = key
		self.settings["layout"] = key
		info = LAYOUTS[key]

		body = QWidget()
		hidden = []
		if key == "compact":
			column = QVBoxLayout(body)
			column.setContentsMargins(0, 0, 0, 0)
			column.setSpacing(12)
			row = QHBoxLayout()
			row.setSpacing(12)
			column.addLayout(row)
			for card in self.gauge_cards:
				row.addWidget(card, 1)
			column.addWidget(self.graph_card, 1)
			hidden = [self.proc_card] + self.chip_list
		elif key == "cockpit":
			outer = QHBoxLayout(body)
			outer.setContentsMargins(0, 0, 0, 0)
			outer.setSpacing(12)
			left = QVBoxLayout()
			left.setSpacing(12)
			outer.addLayout(left, 3)
			left.addWidget(self.graph_card, 3)
			left.addWidget(self.proc_card, 2)
			chips = QGridLayout()
			chips.setSpacing(10)
			left.addLayout(chips)
			for index, chip in enumerate(self.chip_list):
				chips.addWidget(chip, index // 4, index % 4)
			right = QGridLayout()
			right.setSpacing(12)
			outer.addLayout(right, 2)
			for index, card in enumerate(self.gauge_cards[:4]):
				right.addWidget(card, index // 2, index % 2)
			right.addWidget(self.gauge_cards[4], 2, 0, 1, 2)
		else:
			column = QVBoxLayout(body)
			column.setContentsMargins(0, 0, 0, 0)
			column.setSpacing(12)
			row = QHBoxLayout()
			row.setSpacing(12)
			column.addLayout(row, 5)
			for card in self.gauge_cards:
				row.addWidget(card, 1)
			middle = QHBoxLayout()
			middle.setSpacing(12)
			column.addLayout(middle, 4)
			middle.addWidget(self.graph_card, 3)
			middle.addWidget(self.proc_card, 2)
			chips_row = QHBoxLayout()
			chips_row.setSpacing(10)
			column.addLayout(chips_row)
			for chip in self.chip_list:
				chips_row.addWidget(chip, 1)

		for widget in hidden:
			widget.setParent(body)
			widget.hide()
		everything = self.gauge_cards + [self.graph_card, self.proc_card] + self.chip_list
		for widget in everything:
			if widget not in hidden:
				widget.show()

		old = self.body
		self.root.replaceWidget(old, body)
		self.body = body
		old.hide()
		old.deleteLater()
		body.show()

		self.setMinimumSize(info.min_size[0], info.min_size[1])
		self.resize(info.size[0], info.size[1])
		self.title_bar.set_layout_label(info.label)

	def cycle_layout(self):
		self.apply_layout(next_layout(self.layout_key))

	# ----- apparence -----

	def apply_theme(self, key):
		self.theme = THEMES.get(key, THEMES[DEFAULT_THEME])
		self.settings["theme"] = self.theme.key
		self.setStyleSheet(stylesheet(self.theme))
		for card in self._cards:
			card.set_theme(self.theme)
		for gauge in self.gauges:
			gauge.set_theme(self.theme)
		self.graph.set_theme(self.theme)
		self.process_list.set_theme(self.theme)
		self.title_bar.set_theme(self.theme)
		self.overlay.set_theme(self.theme)
		if self.last_sample is not None:
			self._show_diagnostic(self.last_sample)
		self.update()

	def cycle_theme(self):
		self.apply_theme(next_theme(self.theme.key))

	def set_always_on_top(self, on):
		self.settings["always_on_top"] = bool(on)
		was_visible = self.isVisible()
		self.setWindowFlag(Qt.WindowType.WindowStaysOnTopHint, bool(on))
		if was_visible:
			self.show()

	def paintEvent(self, event):
		painter = QPainter(self)
		painter.setRenderHint(QPainter.RenderHint.Antialiasing)
		rect = QRectF(self.rect()).adjusted(1, 1, -1, -1)
		gradient = QLinearGradient(0, 0, 0, self.height())
		gradient.setColorAt(0, qcolor(self.theme.bg))
		gradient.setColorAt(1, qcolor(self.theme.bg2))
		painter.setBrush(QBrush(gradient))
		painter.setPen(QPen(qcolor(self.theme.accent, 90), 1.5))
		painter.drawRoundedRect(rect, 24, 24)
		painter.end()

	# ----- mesures -----

	def apply_sample(self, sample):
		self.samples_received += 1
		self.last_sample = sample
		gpu = sample.gpu
		self.history.push(sample)

		if sample.cpu_ghz:
			cpu_sub = "%.1f GHz" % sample.cpu_ghz
		else:
			cpu_sub = ""
		self.gauge_cpu.set_value(sample.cpu_pct, cpu_sub)
		self.gauge_ram.set_value(sample.ram_pct, "%.1f / %.0f Go" % (sample.ram_used_gb, sample.ram_total_gb))
		if gpu is not None:
			self.gauge_gpu.set_value(gpu.load_pct, short_gpu_name(gpu.name))
			if gpu.vram_pct is not None and gpu.vram_used_mb is not None:
				vram_sub = "%d / %d Mo" % (round(gpu.vram_used_mb), round(gpu.vram_total_mb))
			else:
				vram_sub = ""
			self.gauge_vram.set_value(gpu.vram_pct, vram_sub)
			self.gauge_temp.set_value(gpu.temp_c, "")
		else:
			self.gauge_gpu.set_value(None, "pas de carte NVIDIA")
			self.gauge_vram.set_value(None, "")
			self.gauge_temp.set_value(None, "")

		self.graph.set_all(
			{"cpu": self.history.values("cpu"), "gpu": self.history.values("gpu"), "ram": self.history.values("ram")}
		)
		if sample.top is not None:
			self.process_list.set_rows(sample.top)

		def fmt(value, pattern):
			return "--" if value is None else pattern % value

		self.chips["power"].set_text(fmt(gpu.power_w if gpu else None, "%.0f W"))
		self.chips["clock"].set_text(fmt(gpu.clock_mhz if gpu else None, "%.0f MHz"))
		self.chips["fan"].set_text(fmt(gpu.fan_pct if gpu else None, "%.0f %%"))
		self.chips["cpu_ghz"].set_text(fmt(sample.cpu_ghz, "%.2f GHz"))
		self.chips["disk"].set_text(format_rate(sample.disk_read_bps + sample.disk_write_bps))
		self.chips["net_down"].set_text(format_rate(sample.net_down_bps))
		self.chips["net_up"].set_text(format_rate(sample.net_up_bps))

		self._show_diagnostic(sample)
		self.overlay.update_sample(sample)
		if self.recorder.recording:
			if sample.timestamp - self._last_record >= RECORD_EVERY_SECONDS:
				self._last_record = sample.timestamp
				self.recorder.write(sample)
			self.status_label.setText("\u25cf REC  %s" % format_duration(self.recorder.elapsed))

	def _show_diagnostic(self, sample):
		notes = diagnose(sample)
		if notes:
			text = "\u26a0  " + "   \u2022   ".join(notes[:2])
			color = self.theme.high
		elif sample.gpu is None:
			text = "\u2139  Carte NVIDIA non d\u00e9tect\u00e9e : seules les mesures du processeur et de la m\u00e9moire sont disponibles."
			color = self.theme.dim
		else:
			text = "\u2714  Tout va bien : aucun point faible d\u00e9tect\u00e9."
			color = self.theme.accent
		self.diag_label.setText(text)
		self.diag_label.setStyleSheet("color: %s;" % color)

	# ----- enregistrement, overlay, dossier -----

	def toggle_recording(self, on):
		button = self.title_bar.rec_button
		if on:
			try:
				self.recorder.start()
			except OSError as error:
				button.blockSignals(True)
				button.setChecked(False)
				button.blockSignals(False)
				self.status_label.setText("Enregistrement impossible : %s" % error)
				return
			self._last_record = 0.0
			self.status_label.setText("\u25cf REC d\u00e9marr\u00e9")
			self.status_label.setToolTip(self.recorder.path or "")
		else:
			summary = self.recorder.stop()
			if summary is not None:
				self.status_label.setText(describe(summary))
				self.status_label.setToolTip(summary.path)

	def set_overlay_visible(self, on):
		self.settings["overlay"] = bool(on)
		if on:
			if not self._overlay_placed:
				self._place_overlay()
			if self.last_sample is not None:
				self.overlay.update_sample(self.last_sample)
			self.overlay.show()
		else:
			self.overlay.hide()

	def _overlay_closed(self):
		button = self.title_bar.overlay_button
		button.blockSignals(True)
		button.setChecked(False)
		button.blockSignals(False)
		self.settings["overlay"] = False

	def _place_overlay(self):
		pos = self.settings.get("overlay_pos")
		if pos:
			self.overlay.move(pos[0], pos[1])
		else:
			screen = QGuiApplication.primaryScreen()
			if screen is not None:
				area = screen.availableGeometry()
				self.overlay.move(area.right() - self.overlay.width() - 30, area.top() + 30)
		self._overlay_placed = True

	def open_folder(self):
		folder = self.recorder.folder
		try:
			os.makedirs(folder, exist_ok=True)
			if hasattr(os, "startfile"):
				os.startfile(folder)
		except OSError as error:
			self.status_label.setText("Impossible d'ouvrir le dossier : %s" % error)

	def _restore_position(self):
		pos = self.settings.get("window_pos")
		if pos:
			self.move(pos[0], pos[1])

	# ----- fermeture -----

	def closeEvent(self, event):
		if self.recorder.recording:
			self.recorder.stop()
		if self.sampler is not None:
			self.sampler.stop()
			self.sampler = None
		self.settings["window_pos"] = [self.x(), self.y()]
		if self._overlay_placed:
			self.settings["overlay_pos"] = [self.overlay.x(), self.overlay.y()]
		self.overlay.hide()
		if self.persist:
			settings_store.save(self.settings)
		event.accept()
