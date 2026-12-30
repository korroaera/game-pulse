"""Outils communs aux tests."""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src"))

from gamepulse import sensors  # noqa: E402


def make_sample(**kwargs):
	gpu = sensors.GpuInfo(
		name="NVIDIA GeForce GTX 1070",
		temp_c=61.0,
		load_pct=73.0,
		vram_used_mb=3000.0,
		vram_total_mb=8192.0,
		power_w=120.0,
		clock_mhz=1800.0,
		fan_pct=45.0,
	)
	data = dict(
		cpu_pct=42.0,
		cpu_ghz=4.0,
		ram_pct=55.0,
		ram_used_gb=17.5,
		ram_total_gb=31.9,
		disk_read_bps=2e6,
		disk_write_bps=1e6,
		net_down_bps=5e5,
		net_up_bps=1e5,
		gpu=gpu,
		top=[sensors.ProcInfo("chrome", 12.5, 900.0, 8), sensors.ProcInfo("game", 30.0, 4000.0)],
	)
	data.update(kwargs)
	return sensors.Sample(**data)
