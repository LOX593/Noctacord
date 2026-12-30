"""Exercise only RustcordSetupTest, never the user's installed client or login."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import tempfile
import winreg
import tomllib

ROOT = Path(__file__).resolve().parent.parent
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
SETUP = ROOT / f"dist/Noctacord-Setup-{VERSION}.exe"
KEY = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\RustcordSetupTest"
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
APPROVED = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
NAME = "RustcordSetupTest"


def read(key, value):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as handle:
            return winreg.QueryValueEx(handle, value)[0]
    except FileNotFoundError:
        return None


def exists(key):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key):
            return True
    except FileNotFoundError:
        return False


assert not exists(KEY), "Test identity already exists; refusing to overwrite it"
assert read(RUN, NAME) is None and read(APPROVED, NAME) is None
base = Path(tempfile.mkdtemp(prefix="nocta-installer48-")).resolve()
folder = base / "Другая папка" / "Noctacord"
sentinel = folder / "settings-sentinel.txt"
env = {k: v for k, v in os.environ.items() if not k.startswith("RUSTCORD_")}
env.update(RUSTCORD_HOME=str(folder / "test-home"), RUSTCORD_OFFLINE="1")
results = {}


def install(*flags):
    subprocess.run([str(SETUP), "--test-identity", "--silent", *flags], env=env, check=True, timeout=90)


def disabled():
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, APPROVED) as handle:
        winreg.SetValueEx(handle, NAME, 0, winreg.REG_BINARY, bytes([3]) + bytes(11))


try:
    invalid = base / "not-a-folder"
    invalid.write_text("preserve this file", encoding="utf-8")
    bad = subprocess.run([str(SETUP), "--test-identity", "--silent", "--dir", str(invalid)], env=env, timeout=30)
    assert bad.returncode != 0 and not exists(KEY)
    assert invalid.read_text(encoding="utf-8") == "preserve this file"
    results["file_path_rejected_before_install"] = True
    install("--dir", str(folder))
    exe = folder / "rustcord.exe"
    expected = f'"{exe}"'
    assert exe.is_file() and (folder / "uninstall.exe").is_file()
    assert read(KEY, "InstallLocation") == str(folder)
    assert read(RUN, NAME) == expected, "New install should start with a visible window"
    results["custom_unicode_folder_and_visible_startup"] = True

    # Execute exactly the command Windows will run, with an isolated offline screenshot home.
    preview = base / "startup.png"
    preview_env = dict(env, RUSTCORD_SCREENSHOT=str(preview))
    subprocess.run(expected, env=preview_env, check=True, timeout=35)
    assert preview.is_file()
    results["registered_command_starts_real_client"] = True

    sentinel.write_text("keep my files", encoding="utf-8")
    disabled()
    install("--autostart", "--start-minimized")
    assert read(RUN, NAME) == expected + " --minimized"
    assert read(APPROVED, NAME) is None
    assert read(KEY, "InstallLocation") == str(folder), "Reinstall must reuse chosen folder"
    results["explicit_enable_repairs_disabled_entry_and_selects_tray"] = True

    disabled()
    command_before = read(RUN, NAME)
    install("--update")
    assert read(RUN, NAME) == command_before
    assert read(APPROVED, NAME) == bytes([3]) + bytes(11)
    assert sentinel.read_text(encoding="utf-8") == "keep my files"
    results["silent_update_preserves_disabled_state_folder_and_data"] = True

    install("--no-autostart")
    assert read(RUN, NAME) is None and read(APPROVED, NAME) is None
    results["startup_can_be_disabled"] = True

    install()
    assert read(RUN, NAME) is None, "Reinstall must preserve explicit opt-out"
    results["reinstall_preserves_opt_out"] = True
    moved = base / "Новая папка" / "Noctacord"
    install("--dir", str(moved), "--autostart")
    exe = moved / "rustcord.exe"
    assert read(KEY, "InstallLocation") == str(moved)
    assert read(RUN, NAME) == f'"{exe}"'
    install()
    assert read(KEY, "InstallLocation") == str(moved)
    results["folder_change_updates_registration_and_startup"] = True
    results["version"] = read(KEY, "DisplayVersion")
    results["installed_sha256"] = hashlib.sha256(exe.read_bytes()).hexdigest()
    results["test_folder"] = str(moved)
finally:
    if exists(KEY):
        install("--uninstall")
    assert not exists(KEY) and read(RUN, NAME) is None and read(APPROVED, NAME) is None
    if results.get("custom_unicode_folder_and_visible_startup"):
        assert sentinel.exists(), "Uninstall must not remove unrelated files"
    (ROOT / "dist/qa-setup48-integration.json").write_text(json.dumps(results, ensure_ascii=False, indent=2), encoding="utf-8")

print(json.dumps(results, ensure_ascii=False))
