# CONTRACT
"""Acceptance tests for the packaged desktop app (a frozen PyInstaller build).

In a packaged app the window finds the `vhsphys` binary that ships with it, beside its own
executable or in the bundle's internal folder, after an explicit `--binary` and `$VHSPHYS_BIN`
and before a source checkout's `target/` and the PATH. It also puts its own folders at the front
of the PATH, so an ffmpeg placed beside the app is found by the window and by `vhsphys`. The Windows
and macOS apps have no console: they show a missing tool in a message box, and on Windows the tools
they start open no console window.
"""
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

import pytest

from vhsgui import __main__ as entry
from vhsgui import backend

EXE_SUFFIX = ".exe" if os.name == "nt" else ""


def _fake_exe(path: Path) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("#!/bin/sh\nexit 0\n")
    path.chmod(0o755)
    return path


@pytest.fixture
def frozen_app(tmp_path, monkeypatch):
    """A packaged app in `tmp_path/app` with an internal folder, run without $VHSPHYS_BIN."""
    app = tmp_path / "app"
    internal = app / "_internal"
    internal.mkdir(parents=True)
    monkeypatch.setattr(sys, "frozen", True, raising=False)
    monkeypatch.setattr(sys, "executable", str(_fake_exe(app / ("vhs-phys" + EXE_SUFFIX))))
    monkeypatch.setattr(sys, "_MEIPASS", str(internal), raising=False)
    monkeypatch.delenv("VHSPHYS_BIN", raising=False)
    monkeypatch.setenv("PATH", str(tmp_path / "empty"))
    return app


def test_a_source_checkout_has_no_bundle_folders(monkeypatch):
    monkeypatch.delattr(sys, "frozen", raising=False)
    monkeypatch.delattr(sys, "_MEIPASS", raising=False)
    assert backend.bundle_dirs() == []


def test_the_bundle_folders_are_the_app_folder_then_the_internal_folder(frozen_app):
    assert backend.bundle_dirs() == [frozen_app.resolve(), (frozen_app / "_internal").resolve()]


def test_a_packaged_app_finds_the_binary_beside_itself(frozen_app):
    exe = _fake_exe(frozen_app / ("vhsphys" + EXE_SUFFIX))
    assert backend.find_binary() == exe.resolve()


def test_a_packaged_app_finds_the_binary_in_its_internal_folder(frozen_app):
    exe = _fake_exe(frozen_app / "_internal" / ("vhsphys" + EXE_SUFFIX))
    assert backend.find_binary() == exe.resolve()


def test_the_binary_beside_the_app_comes_before_the_internal_one(frozen_app):
    beside = _fake_exe(frozen_app / ("vhsphys" + EXE_SUFFIX))
    _fake_exe(frozen_app / "_internal" / ("vhsphys" + EXE_SUFFIX))
    assert backend.find_binary() == beside.resolve()


def test_the_argument_and_the_environment_still_come_first(frozen_app, tmp_path, monkeypatch):
    _fake_exe(frozen_app / ("vhsphys" + EXE_SUFFIX))
    a, b = _fake_exe(tmp_path / "a"), _fake_exe(tmp_path / "b")
    assert backend.find_binary(str(a)) == a
    monkeypatch.setenv("VHSPHYS_BIN", str(b))
    assert backend.find_binary() == b


def test_a_packaged_app_puts_its_folders_first_on_the_path(frozen_app, monkeypatch):
    monkeypatch.setenv("PATH", os.pathsep.join(["/usr/local/bin", "/usr/bin"]))
    entry.add_bundle_to_path()
    parts = os.environ["PATH"].split(os.pathsep)
    assert parts[:2] == [str(frozen_app.resolve()), str((frozen_app / "_internal").resolve())]
    assert parts[2:] == ["/usr/local/bin", "/usr/bin"]
    # a second call does not add them again
    entry.add_bundle_to_path()
    assert os.environ["PATH"].split(os.pathsep).count(str(frozen_app.resolve())) == 1


def test_an_ffmpeg_beside_the_app_is_found(frozen_app):
    ffmpeg = _fake_exe(frozen_app / ("ffmpeg" + EXE_SUFFIX))
    entry.add_bundle_to_path()
    import shutil

    assert Path(shutil.which("ffmpeg")).resolve() == ffmpeg.resolve()


def test_the_path_is_left_alone_outside_a_packaged_app(monkeypatch):
    monkeypatch.delattr(sys, "frozen", raising=False)
    monkeypatch.delattr(sys, "_MEIPASS", raising=False)
    monkeypatch.setenv("PATH", "/usr/bin")
    entry.add_bundle_to_path()
    assert os.environ["PATH"] == "/usr/bin"


# The Windows and macOS apps are built without a console, so a failure printed on stderr is never
# seen: the window would just not open. They say it in a message box instead.


@pytest.fixture
def no_console_app(frozen_app, monkeypatch):
    """The packaged Windows app with its binary but no ffmpeg; the message boxes it shows are collected."""
    _fake_exe(frozen_app / ("vhsphys" + EXE_SUFFIX))
    monkeypatch.setattr(entry, "PLATFORM", "win32")
    monkeypatch.delenv("QT_QPA_PLATFORM", raising=False)
    shown: list[str] = []
    monkeypatch.setattr(entry, "show_dialog", shown.append)
    return shown


def test_a_packaged_windows_app_says_in_a_box_that_ffmpeg_is_missing(no_console_app):
    assert entry.main([]) == entry.EXIT_MISSING_TOOL
    assert no_console_app == [entry.MISSING_WINDOWS_FFMPEG]
    assert "installer" in entry.MISSING_WINDOWS_FFMPEG and "ffprobe.exe" in entry.MISSING_WINDOWS_FFMPEG


def test_a_packaged_windows_app_says_in_a_box_that_ffprobe_is_missing(no_console_app, frozen_app):
    _fake_exe(frozen_app / ("ffmpeg" + EXE_SUFFIX))
    assert entry.main([]) == entry.EXIT_MISSING_TOOL
    assert no_console_app == [entry.MISSING_WINDOWS_FFPROBE]


def test_a_screenshot_or_an_offscreen_display_gets_no_box(no_console_app, tmp_path, monkeypatch):
    assert entry.main(["--screenshot", str(tmp_path / "shot.png")]) == entry.EXIT_MISSING_TOOL
    monkeypatch.setenv("QT_QPA_PLATFORM", "offscreen")
    assert entry.main([]) == entry.EXIT_MISSING_TOOL
    assert no_console_app == []


def test_an_app_with_a_console_only_prints(no_console_app, monkeypatch, capsys):
    monkeypatch.setattr(entry, "PLATFORM", "linux")
    assert entry.main([]) == entry.EXIT_MISSING_TOOL
    assert no_console_app == []
    assert entry.MISSING_BUNDLED_FFMPEG in capsys.readouterr().err


def test_the_tools_start_without_a_console_window_on_windows(monkeypatch):
    monkeypatch.setattr(subprocess, "CREATE_NO_WINDOW", 0x08000000, raising=False)
    monkeypatch.setattr(sys, "platform", "win32")
    assert backend.spawn_options() == {"creationflags": subprocess.CREATE_NO_WINDOW}
    monkeypatch.setattr(sys, "platform", "linux")
    assert backend.spawn_options() == {}
