"""Composants graphiques : cartes arrondies, jauges animees, courbes lumineuses."""

from PySide6.QtCore import QEasingCurve, QPointF, QRectF, Qt, QVariantAnimation
from PySide6.QtGui import (
	QBrush,
	QColor,
	QFont,
	QFontDatabase,
	QLinearGradient,
	QPainter,
	QPainterPath,
	QPen,
	QPixmap,
)
from PySide6.QtWidgets import QFrame, QLabel, QVBoxLayout, QWidget

from .formatting import format_ram
from .theme import DEFAULT_THEME, THEMES, load_color, temp_color

FONT_FAMILY = "Segoe UI"

_ALIGN_CENTER = Qt.AlignmentFlag.AlignCenter
_ALIGN_RIGHT = Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter
_ALIGN_LEFT = Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter


def choose_font_family() -> str:
	"""Prend Bahnschrift (police 'techno' de Windows 10) si elle existe."""
	global FONT_FAMILY
	families = set(QFontDatabase.families())
	for name in ("Bahnschrift", "Segoe UI", "Arial"):
		if name in families:
			FONT_FAMILY = name
			break
	return FONT_FAMILY


def make_font(pixel_size: float, bold: bool = False, spacing: float = 0.0) -> QFont:
	font = QFont(FONT_FAMILY)
	font.setPixelSize(max(6, int(round(pixel_size))))
	font.setBold(bold)
	if spacing:
		font.setLetterSpacing(QFont.SpacingType.AbsoluteSpacing, spacing)
	return font


def qcolor(hex_color: str, alpha: int = 255) -> QColor:
	color = QColor(hex_color)
	color.setAlpha(alpha)
	return color


class Card(QFrame):
	"""Carte au fond sombre et aux coins arrondis."""

	def __init__(self, theme=None, radius: float = 18, parent=None):
		super().__init__(parent)
		self.theme = theme or THEMES[DEFAULT_THEME]
		self.radius = radius

	def set_theme(self, theme) -> None:
		self.theme = theme
		self.update()

	def paintEvent(self, event):
		painter = QPainter(self)
		painter.setRenderHint(QPainter.RenderHint.Antialiasing)
		rect = QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5)
		painter.setPen(QPen(qcolor(self.theme.border), 1))
		painter.setBrush(qcolor(self.theme.card))
		painter.drawRoundedRect(rect, self.radius, self.radius)
		painter.end()


class StatChip(Card):
	"""Petite carte : un titre gris et une valeur."""

	def __init__(self, title: str, theme=None, parent=None):
		super().__init__(theme, 14, parent)
		layout = QVBoxLayout(self)
		layout.setContentsMargins(14, 8, 14, 9)
		layout.setSpacing(0)
		self.title_label = QLabel(title.upper())
		self.title_label.setObjectName("chipTitle")
		self.value_label = QLabel("--")
		self.value_label.setObjectName("chipValue")
		layout.addWidget(self.title_label)
		layout.addWidget(self.value_label)

	def set_text(self, text: str) -> None:
		self.value_label.setText(text)


class GaugeWidget(QWidget):
	"""Jauge circulaire animee avec lueur ; sa couleur suit la charge."""

	def __init__(self, title, unit="%", maximum=100.0, kind="load", theme=None, parent=None):
		super().__init__(parent)
		self.title = title
		self.unit = unit
		self.maximum = float(maximum)
		self.kind = kind  # "load" ou "temp"
		self.theme = theme or THEMES[DEFAULT_THEME]
		self.subtitle = ""
		self.value = None  # vraie valeur, affichee en chiffres
		self.shown = 0.0  # valeur animee, utilisee pour l'arc
		self.animation = QVariantAnimation(self)
		self.animation.setDuration(350)
		self.animation.setEasingCurve(QEasingCurve.Type.OutCubic)
		self.animation.valueChanged.connect(self._on_animation)
		self.setMinimumSize(140, 150)

	def set_theme(self, theme) -> None:
		self.theme = theme
		self.update()

	def set_value(self, value, subtitle: str = "") -> None:
		self.subtitle = subtitle
		self.value = value
		self.animation.stop()
		if value is None:
			self.shown = 0.0
			self.update()
			return
		self.animation.setStartValue(float(self.shown))
		self.animation.setEndValue(float(value))
		self.animation.start()

	def _on_animation(self, value) -> None:
		self.shown = float(value)
		self.update()

	def fraction(self) -> float:
		if self.maximum <= 0:
			return 0.0
		return max(0.0, min(1.0, self.shown / self.maximum))

	def color(self) -> str:
		if self.value is None:
			return self.theme.dim
		if self.kind == "temp":
			return temp_color(self.shown, self.theme)
		return load_color(self.shown / self.maximum * 100.0, self.theme)

	def paintEvent(self, event):
		painter = QPainter(self)
		painter.setRenderHint(QPainter.RenderHint.Antialiasing)
		width, height = float(self.width()), float(self.height())
		top, bottom = 26.0, 24.0
		side = max(40.0, min(width - 12.0, height - top - bottom))
		left = (width - side) / 2.0
		pen_width = side * 0.085
		margin = pen_width / 2.0 + 9.0
		arc_rect = QRectF(left + margin, top + margin, side - 2 * margin, side - 2 * margin)
		cap = Qt.PenCapStyle.RoundCap
		solid = Qt.PenStyle.SolidLine

		painter.setFont(make_font(12, True, 1.6))
		painter.setPen(qcolor(self.theme.dim))
		painter.drawText(QRectF(0, 4, width, 20), _ALIGN_CENTER, self.title)

		painter.setBrush(Qt.BrushStyle.NoBrush)
		painter.setPen(QPen(qcolor(self.theme.track), pen_width, solid, cap))
		painter.drawArc(arc_rect, 225 * 16, -270 * 16)

		color = self.color()
		fraction = self.fraction()
		if self.value is not None and fraction > 0.005:
			span = int(-270 * 16 * fraction)
			for extra, alpha in ((pen_width * 1.9, 28), (pen_width * 1.35, 55)):
				painter.setPen(QPen(qcolor(color, alpha), extra, solid, cap))
				painter.drawArc(arc_rect, 225 * 16, span)
			painter.setPen(QPen(qcolor(color), pen_width, solid, cap))
			painter.drawArc(arc_rect, 225 * 16, span)

		center_y = top + side / 2.0
		if self.value is None:
			painter.setFont(make_font(side * 0.17, True))
			painter.setPen(qcolor(self.theme.dim))
			painter.drawText(QRectF(left, center_y - side * 0.15, side, side * 0.3), _ALIGN_CENTER, "N/A")
		else:
			painter.setFont(make_font(side * 0.25, True))
			painter.setPen(qcolor(self.theme.text))
			painter.drawText(
				QRectF(left, center_y - side * 0.22, side, side * 0.34), _ALIGN_CENTER, "%d" % round(self.value)
			)
			painter.setFont(make_font(side * 0.095, True))
			painter.setPen(qcolor(color))
			painter.drawText(QRectF(left, center_y + side * 0.10, side, side * 0.14), _ALIGN_CENTER, self.unit)

		painter.setFont(make_font(11))
		painter.setPen(qcolor(self.theme.dim))
		painter.drawText(QRectF(0, top + side, width, bottom), _ALIGN_CENTER, self.subtitle)
		painter.end()


class GraphWidget(QWidget):
	"""Courbes en direct avec lueur et degrade sous la ligne."""

	def __init__(self, series, size=120, theme=None, parent=None):
		super().__init__(parent)
		self.series = list(series)  # [(cle, texte, nom_de_couleur_dans_le_theme)]
		self.size_points = size
		self.theme = theme or THEMES[DEFAULT_THEME]
		self.data = {key: [] for key, _text, _attr in self.series}
		self.setMinimumHeight(190)

	def set_theme(self, theme) -> None:
		self.theme = theme
		self.update()

	def set_all(self, mapping) -> None:
		for key, values in mapping.items():
			self.data[key] = list(values)
		self.update()

	def paintEvent(self, event):
		painter = QPainter(self)
		painter.setRenderHint(QPainter.RenderHint.Antialiasing)
		width, height = float(self.width()), float(self.height())
		plot = QRectF(36, 34, max(10.0, width - 48), max(10.0, height - 46))

		painter.setFont(make_font(10))
		for step in (0, 25, 50, 75, 100):
			y = plot.bottom() - plot.height() * step / 100.0
			style = Qt.PenStyle.DotLine if 0 < step < 100 else Qt.PenStyle.SolidLine
			painter.setPen(QPen(qcolor(self.theme.border, 150), 1, style))
			painter.drawLine(QPointF(plot.left(), y), QPointF(plot.right(), y))
			painter.setPen(qcolor(self.theme.dim))
			painter.drawText(QRectF(0, y - 8, plot.left() - 6, 16), _ALIGN_RIGHT, "%d" % step)

		step_x = plot.width() / float(max(1, self.size_points - 1))
		for key, _text, attr in self.series:
			values = self.data.get(key) or []
			if len(values) < 2:
				continue
			color = getattr(self.theme, attr)
			count = len(values)
			points = []
			for index, value in enumerate(values):
				x = plot.right() - (count - 1 - index) * step_x
				y = plot.bottom() - plot.height() * max(0.0, min(100.0, value)) / 100.0
				points.append(QPointF(x, y))
			path = QPainterPath(points[0])
			for point in points[1:]:
				path.lineTo(point)
			fill = QPainterPath(path)
			fill.lineTo(points[-1].x(), plot.bottom())
			fill.lineTo(points[0].x(), plot.bottom())
			fill.closeSubpath()
			gradient = QLinearGradient(0, plot.top(), 0, plot.bottom())
			gradient.setColorAt(0, qcolor(color, 60))
			gradient.setColorAt(1, qcolor(color, 0))
			painter.fillPath(fill, QBrush(gradient))
			painter.setBrush(Qt.BrushStyle.NoBrush)
			round_cap = Qt.PenCapStyle.RoundCap
			round_join = Qt.PenJoinStyle.RoundJoin
			solid = Qt.PenStyle.SolidLine
			painter.setPen(QPen(qcolor(color, 40), 7, solid, round_cap, round_join))
			painter.drawPath(path)
			painter.setPen(QPen(qcolor(color), 2.2, solid, round_cap, round_join))
			painter.drawPath(path)

		legend_x = plot.left()
		painter.setFont(make_font(12, True))
		metrics = painter.fontMetrics()
		for key, text, attr in self.series:
			values = self.data.get(key) or []
			last = values[-1] if values else 0.0
			color = getattr(self.theme, attr)
			painter.setPen(Qt.PenStyle.NoPen)
			painter.setBrush(qcolor(color))
			painter.drawEllipse(QPointF(legend_x + 5, 17), 5, 5)
			label = "%s %d%%" % (text, round(last))
			painter.setPen(qcolor(self.theme.text))
			painter.drawText(QPointF(legend_x + 16, 22), label)
			legend_x += metrics.horizontalAdvance(label) + 40
		painter.end()


class ProcessList(QWidget):
	"""Les processus les plus gourmands, avec une barre derriere chaque ligne."""

	ROW_HEIGHT = 34

	def __init__(self, theme=None, max_rows=6, parent=None):
		super().__init__(parent)
		self.theme = theme or THEMES[DEFAULT_THEME]
		self.max_rows = max_rows
		self.rows = []
		self.setMinimumHeight(max_rows * self.ROW_HEIGHT + 4)

	def set_theme(self, theme) -> None:
		self.theme = theme
		self.update()

	def set_rows(self, rows) -> None:
		self.rows = list(rows)[: self.max_rows]
		self.update()

	def paintEvent(self, event):
		painter = QPainter(self)
		painter.setRenderHint(QPainter.RenderHint.Antialiasing)
		width = float(self.width())
		top_cpu = max([row.cpu_pct for row in self.rows] + [0.0])
		for index, row in enumerate(self.rows):
			y = index * self.ROW_HEIGHT
			if top_cpu > 0.5:
				bar = width * min(1.0, row.cpu_pct / top_cpu)
				painter.setPen(Qt.PenStyle.NoPen)
				painter.setBrush(qcolor(self.theme.accent, 38))
				painter.drawRoundedRect(QRectF(0, y + 2, max(6.0, bar), self.ROW_HEIGHT - 4), 9, 9)
			painter.setFont(make_font(12))
			right_text = "%.1f %%   %s" % (row.cpu_pct, format_ram(row.ram_mb))
			right_width = painter.fontMetrics().horizontalAdvance(right_text)
			painter.setPen(qcolor(self.theme.dim))
			painter.drawText(QRectF(0, y, width - 10, self.ROW_HEIGHT), _ALIGN_RIGHT, right_text)
			painter.setFont(make_font(13, True))
			name = painter.fontMetrics().elidedText(
				row.label, Qt.TextElideMode.ElideRight, int(max(20.0, width - right_width - 36))
			)
			painter.setPen(qcolor(self.theme.text))
			painter.drawText(QRectF(10, y, width - 20, self.ROW_HEIGHT), _ALIGN_LEFT, name)
		painter.end()


def make_app_pixmap(size: int = 256) -> QPixmap:
	"""Dessine l'icone de l'application (arc neon + battement de coeur)."""
	pixmap = QPixmap(size, size)
	pixmap.fill(Qt.GlobalColor.transparent)
	painter = QPainter(pixmap)
	painter.setRenderHint(QPainter.RenderHint.Antialiasing)
	theme = THEMES[DEFAULT_THEME]
	gradient = QLinearGradient(0, 0, size, size)
	gradient.setColorAt(0, qcolor("#0e1126"))
	gradient.setColorAt(1, qcolor("#080a12"))
	painter.setBrush(QBrush(gradient))
	painter.setPen(QPen(qcolor(theme.border), size * 0.02))
	painter.drawRoundedRect(QRectF(size * 0.04, size * 0.04, size * 0.92, size * 0.92), size * 0.22, size * 0.22)
	painter.setBrush(Qt.BrushStyle.NoBrush)
	painter.setPen(QPen(qcolor(theme.accent), size * 0.07, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
	painter.drawArc(QRectF(size * 0.2, size * 0.2, size * 0.6, size * 0.6), 225 * 16, -200 * 16)
	path = QPainterPath(QPointF(size * 0.22, size * 0.55))
	for x, y in ((0.40, 0.55), (0.47, 0.35), (0.55, 0.72), (0.62, 0.50), (0.78, 0.50)):
		path.lineTo(size * x, size * y)
	pen = QPen(qcolor(theme.accent2), size * 0.05, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin)
	painter.setPen(pen)
	painter.drawPath(path)
	painter.end()
	return pixmap
