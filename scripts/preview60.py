"""Offline Noctacord UI captures. Uses the screenshot fixtures credited in README.md.

python -I scripts/preview60.py --exe path/to/rustcord.exe [--only chat,call,stream]
python -I scripts/preview60.py --exe dist/Noctacord-0.1.61.exe --gallery
All captures use temporary copies of both the binary and the demo home.
"""
import argparse
import datetime as dt
import json
import os
from pathlib import Path
import runpy
import shutil
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "dist" / "preview60"
README = runpy.run_path(str(ROOT / "scripts" / "readme-shots.py"))
GENERAL, LOUNGE = README["GENERAL"], README["LOUNGE"]
FRAME = Path(README["FRAME"])
DISTRICT = ROOT / "assets/night/district.png"
DM = "1565443437363200027"
VOICE = f"voice:{LOUNGE},channel:{LOUNGE}"
SHOTS = {
    "chat": dict(open="members", size="1360x876"),
    "call": dict(open=VOICE, call="people"),
    "stream": dict(open=VOICE, call=f"people,stream:{FRAME},focus", frames=65),
    "profile": dict(open="members,profile"),
    "settings": dict(open="settings:appearance"),
    "login": dict(login="email"),
    "narrow": dict(open="members", size="800x620"),
    "light": dict(open="members", theme="Lilac"),
    "zoom": dict(open="members", size="1080x720", zoom=1.25),
    "dm": dict(open=f"channel:{DM}"),
    "friends": dict(open="friends"),
    "picker": dict(open=VOICE, call="people,picker"),
    "voice-settings": dict(open="settings:voice"),
    "server": dict(open="members,server-menu"),
    "switcher": dict(open="members,switcher"),
    "compact-login": dict(login="email", size="720x420"),
    "compact-call": dict(open=VOICE, call="people", size="840x560"),
    "compact-settings": dict(open="settings:appearance", size="840x560"),
    "compact": dict(open="members", size="720x420"),
    "chat-voice": dict(open=f"members,voice:{LOUNGE},channel:{GENERAL}", call="people", size="1360x876"),
    "compact-friends": dict(open="friends", size="720x480"),
    "compact-stream": dict(open=VOICE, call=f"people,stream:{FRAME},focus", frames=65, size="800x580"),
    "editor": dict(open="settings:theme-editor"),
}
GALLERY = {
    "main": dict(SHOTS["chat-voice"], size="1360x850", city=True),
    "stream": dict(SHOTS["stream"], frames=14),
    "login": SHOTS["login"],
    "call": SHOTS["call"],
    "dm": SHOTS["dm"],
    "settings": SHOTS["settings"],
    "profile": dict(SHOTS["profile"], city=True),
    "plugins": dict(open="settings:plugins", plugins="PlatformIndicators,ImageZoom,CopyUserURLs"),
    "light": dict(SHOTS["light"], city=True),
    "viewer": dict(open="members", city=True, click="610x400"),
}
PEOPLE = {
    "rosc": ("Лёша", "lesha.m"),
    "alice": ("Соня", "sonya.film"),
    "bobby": ("Макс", "max.orbit"),
    "cara.k": ("Мира", "mira.neon"),
    "dan_ops": ("Даня", "dan.labs"),
}
CHAT = [
    ("Макс", "Я снова проехал свою остановку. Кто ещё в городе?"),
    ("Соня", "я на мосту, тут весь центр в тумане"),
    ("Мира", "Сфоткай с той стороны, где трамваи"),
    ("Соня", "уже! выложу в <#1565443437363200012>, как доеду"),
    ("Даня", "Кто помнит, во сколько сегодня играем?"),
    ("Лёша", "В десять. Начнём с пары раундов на захват флага"),
    ("Соня", "а мост на той карте вообще можно перепрыгнуть?"),
    ("Макс", "Да, но только с разбега. Мира вчера так унесла флаг"),
    ("Мира", "Вот тут я прыгнула с парапета прямо на мост", FRAME),
    ("Лёша", "Так вот как ты меня обошла. Я до конца ждал у арки"),
    ("Соня", "Мир, покажешь ещё раз на стриме?"),
    ("Мира", "Да, заходите в канал «На крыше». Я уже в игре"),
]
DIRECT = [
    ("Соня", "Ты завтра свободен после семи?"),
    ("Лёша", "Да, а что?"),
    ("Соня", "Хочу пройтись по набережной с камерой, пока ещё висят гирлянды"),
    ("Лёша", "У старого моста? Там сейчас трамваи не ходят"),
    ("Соня", "да, зато рельсы блестят, и можно снять всю улицу без машин"),
    ("Лёша", "Тогда встречаемся в половине восьмого у кинотеатра"),
    ("Соня", "Отлично, я захвачу штатив"),
]
CITY_CHAT = [
    ("Соня", "Закиньте сюда варианты обложки для сервера"),
    ("Макс", "Мне нравится та, где с крыши видно весь город"),
    ("Лёша", "Мир, у тебя осталась версия с котом?"),
    ("Мира", "Да, я ещё добавила ему наушники", DISTRICT),
    ("Даня", "О, на наушниках наша луна!"),
    ("Соня", "Берём. А можешь скинуть обои для рабочего стола?"),
    ("Мира", "Сейчас закину в <#1565443437363200012>"),
]


def conversation(template, users, channel, lines):
    result = []
    # Use matching local times and snowflakes. No clock or account settings change.
    time = dt.datetime.now().astimezone().replace(hour=21, minute=42, second=0, microsecond=0)
    for i, (name, content, *attachments) in enumerate(lines):
        time += dt.timedelta(seconds=(25, 47, 82, 34)[i % 4])
        ident = ((int(time.timestamp()) * 1000 - 1420070400000) << 22) + int(channel[-3:])
        msg = dict(template, id=str(ident), channel_id=channel, author=users[name],
                   timestamp=time.isoformat(), content=content, mentions=[], embeds=[],
                   reactions=[], attachments=[])
        if channel == DM:
            msg["guild_id"] = None
        elif attachments:
            url = README["SHARED_IMAGE"]
            # Empty proxy uses the original URL seeded in the offline fixture at every scale.
            image, = attachments
            city = image == DISTRICT
            msg["attachments"] = [dict(id="1", filename=image.name, url=url, proxy_url="",
                                       content_type="image/png" if city else "image/jpeg",
                                       width=960, height=720 if city else 600,
                                       size=image.stat().st_size, flags=0)]
            msg["reactions"] = [dict(emoji=dict(name="🔥"), count=3, me=True)]
        result.append(msg)
    return [channel, result]


def prepare(home, options):
    README["make_home"](home, options.get("theme"), ROOT / "tests/fixtures/media/demo.png")
    config = home / "config/settings.toml"
    with config.open("a", encoding="utf-8") as file:
        file.write(f'ui_language = "ru"\nzoom = {options.get("zoom", 1.0)}\n')
    path = home / "cache/snapshot.json"
    if "login" in options:
        path.unlink()
        return
    data = json.loads(path.read_bytes())
    users = {}
    for user in [data["me"], *data["users"]]:
        name, handle = PEOPLE[user["username"]]
        user.update(global_name=name, username=handle)
        users[name] = user
    for guild, name in zip(data["guilds"], ("Ночной город", "Фотоклуб", "Радиоволна")):
        guild["name"] = name
        guild["roles"][1].update(name="Организаторы", color=0x71CAB6)
        guild["roles"][2].update(name="Игроки", color=0)
    channels = data["guilds"][0]["channels"]
    labels = ("Площадь", "общий", "ищу-команду", "фотоплёнка", "Голосовые", "На крыше")
    for channel, label in zip(channels, labels):
        channel.update(name=label, topic=None)
    channels[1]["topic"] = "Вечерние игры и встречи в городе"
    for i, label in enumerate(("Аркада", "Кинозал")):
        channels.append(dict(channels[5], id=str(int(LOUNGE) + 100 + i), name=label, position=i+1))
    template = data["recent_messages"][0][1][-1]
    if options.get("city"):
        README["seed"](home / "cache/images", README["SHARED_IMAGE"], DISTRICT)
    general = conversation(template, users, GENERAL, CITY_CHAT if options.get("city") else CHAT)
    direct = conversation(template, users, DM, DIRECT)
    data["recent_messages"] = [general, direct]
    channels[1]["last_message_id"] = general[1][-1]["id"]
    data["private_channels"][0]["last_message_id"] = direct[1][-1]["id"]
    data["private_channels"][-1]["name"] = "Выходные за городом"
    data["read_states"][0].update(last_message_id=general[1][-1]["id"], mention_count=0)
    path.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")


def capture(exe, folder, name, options):
    home = exe.parent / name
    prepare(home, options)
    out = home / f"{name}.png"
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith(("RUSTCORD_", "NOCTACORD_"))}
    env.update(RUSTCORD_HOME=str(home), RUSTCORD_OFFLINE="1", RUSTCORD_SCREENSHOT=str(out),
               RUSTCORD_WINDOW_SIZE=options.get("size", "1360x850"), RUSTCORD_POINTER="4000x4000",
               RUSTCORD_SCREENSHOT_FRAME=str(options.get("frames", 30)),
               RUSTCORD_OPEN="status:online," + options.get("open", ""),
               RUSTCORD_FAKE_GAME="Red Eclipse", RUSTCORD_MSG_DEMO="online")
    if "login" in options:
        env["RUSTCORD_LOGIN_TAB"] = options["login"]
    if "call" in options:
        env["RUSTCORD_CALL_DEMO"] = options["call"]
    if "click" in options:
        # Use the client's offline input hook to open the real chat attachment.
        env.update(RUSTCORD_POINTER=options["click"], RUSTCORD_CLICK="left",
                   RUSTCORD_POINTER_AT="15:4000x4000")
    if "plugins" in options:
        env["RUSTCORD_PLUGINS"] = options["plugins"]
    subprocess.run([exe], cwd=home, env=env, timeout=90, check=True)
    with out.open("rb") as file:
        header = file.read(24)
    if not header.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError(f"{name}: invalid image")
    width, height = struct.unpack(">II", header[16:])
    dest = folder / out.name
    shutil.copyfile(out, dest)
    print(f"{width}x{height}  {dest}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", required=True, type=Path)
    parser.add_argument("--only", help="comma-separated names: " + ", ".join(SHOTS)
                        + ". With --gallery: " + ", ".join(GALLERY))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--before", action="store_true", help="write the baseline to a separate subfolder")
    mode.add_argument("--gallery", action="store_true", help="refresh the README screenshots in docs/screenshots")
    args = parser.parse_args()
    shots = GALLERY if args.gallery else SHOTS
    names = args.only.split(",") if args.only else list(shots)
    if set(names) - shots.keys():
        parser.error("Unknown capture name")
    if "setup" in args.exe.name.lower():
        parser.error("Expected the client executable, not an installer")
    folder = OUTPUT / "before" if args.before else OUTPUT
    if args.gallery:
        # Each release uses a distinct path so cached GitHub previews cannot show an older UI.
        folder = ROOT / "docs/screenshots/0.1.61"
    folder.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(prefix="nocta-preview-") as tmp:
        exe = Path(tmp) / "rustcord.exe"
        shutil.copyfile(args.exe, exe)
        for name in names:
            capture(exe, folder, name, shots[name])


if __name__ == "__main__":
    main()
