# SPDX-License-Identifier: GPL-3.0-or-later
"""Only inside trial_audio's network, mount, PID and device namespaces."""
from array import array
from contextlib import contextmanager
import json
import os
from pathlib import Path
import subprocess as sp
import tempfile
import time


def output(*command, env=None):
    return sp.check_output(command, env=env, text=True, stderr=sp.PIPE, timeout=3).strip()


def wait(label, check, ready=bool):
    deadline = time.monotonic() + 6
    value = None
    while time.monotonic() < deadline:
        try:
            value = check()
            if ready(value):
                return value
        except sp.CalledProcessError as error:
            value = error.stderr
        time.sleep(0.05)
    raise AssertionError(f"Timed out waiting for {label}, last result {value!r}")


@contextmanager
def service(env, *command, stdout=None):
    with tempfile.TemporaryFile() as log, sp.Popen(
            command, env=env, stdout=stdout, stderr=log) as process:
        try:
            yield
        finally:
            if process.poll() is not None:
                log.seek(max(0, log.tell() - 1000))
                raise AssertionError((command, process.returncode, log.read()))
            process.terminate()
            try:
                process.wait(timeout=3)
            except sp.TimeoutExpired:
                process.kill()


def create(name):
    output("pw-cli", "create-node", "adapter",
           "{ factory.name=support.null-audio-sink media.class=Audio/Sink "
           f"node.name={name} node.description={name} "
           "audio.position=[ FL FR ] object.linger=true }")

    def find():
        nodes = json.loads(output("pw-dump"))
        return next((str(node["id"]) for node in nodes if node["type"] == "PipeWire:Interface:Node"
                     and node["info"]["props"]["node.name"] == name), None)

    return wait(name, find)


def state():
    """Wait for native and Pulse clients to agree on the same default."""
    name = output("pactl", "get-default-sink")
    sinks = json.loads(output("pactl", "-f", "json", "list", "sinks"))
    sink = next((s for s in sinks if s["name"] == name), None)
    if not sink or f'node.name = "{name}"' not in output("wpctl", "inspect", "@DEFAULT_AUDIO_SINK@"):
        return None
    values = [round(channel["value"] * 100 / 65536) for channel in sink["volume"].values()]
    if len(values) != 2 or values[0] != values[1]:
        return None
    muted = sink["mute"]
    level = f"Volume: {values[0] / 100:.2f}" + (" [MUTED]" if muted else "")
    if output("wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@") == level:
        return name, values[0], muted


def expect(name, volume=None, muted=False):
    def matches(observed):
        return observed and observed[0] == name and (
            volume is None or observed[1:] == (volume, muted))

    wait(f"{name} volume={volume} muted={muted}", state, matches)
    if volume is not None:
        print(f"Confirmed {name} {volume}% muted={muted}", flush=True)


def play(player, target):
    # Only the monitor of our own virtual output inside the device namespace.
    pcm = (b"\x00\x20" * 48 + b"\x00\xe0" * 48) * 300
    with tempfile.TemporaryFile() as samples:
        with service(None, "parec", "--raw", "-d", target + ".monitor", "--latency-msec=20",
                     "--format=s16le", "--channels=2", "--rate=48000", stdout=samples):
            wait("monitor ready", lambda: samples.tell() > 0)
            args = [player, "--raw", "--channels=2", "--rate=48000"]
            if player == "pw-play":
                args.append("-")
            sp.run(args, input=pcm, check=True, timeout=5)
        samples.seek(0)
        wave = array("h", samples.read())
        assert min(wave) < -100 and max(wave) > 100, (min(wave), max(wave))
    print(f"{player} reached {target}", flush=True)


def unavailable(*command, env=None):
    result = sp.run(command, env=env, capture_output=True, timeout=3)
    assert result.returncode > 0, (command, result.returncode)


def run():
    runtime = Path(f"/run/user/{os.getuid()}")
    private = Path("/tmp/private")
    assert Path.cwd() == Path.home() and Path(os.environ["XDG_RUNTIME_DIR"]) == private
    assert not runtime.exists() and "DBUS_SESSION_BUS_ADDRESS" in os.environ
    private.chmod(0o700)
    runtime.mkdir(mode=0o700, parents=True)
    provider = dict(os.environ, XDG_RUNTIME_DIR=str(runtime))
    server = provider.pop("PULSE_SERVER")
    directory = provider.pop("PIPEWIRE_RUNTIME_DIR")
    assert server == f"unix:{runtime}/pulse/native" and directory == str(runtime)
    pulse = Path.home() / ".config/pulse"
    pulse.mkdir(parents=True)
    (pulse / "client.conf").write_text("autospawn = no\n")
    unavailable("pactl", "info")
    unavailable("wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@")
    with service(provider, "pipewire"):
        wait("PipeWire", lambda: output("pw-cli", "info", "0"))
        with service(provider, "wireplumber", "-p", "policy"), service(provider, "pipewire-pulse"):
            wait("Pulse", lambda: output("pactl", "info"))
            desk = create("Desk")
            expect("Desk")
            # Negative control for the original trial environment.
            old = dict(provider, XDG_RUNTIME_DIR=str(private))
            unavailable("pactl", "info", env=old)
            unavailable("wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@", env=old)
            output("wpctl", "set-volume", desk, "42%")
            expect("Desk", 42)
            output("pactl", "set-sink-mute", "Desk", "1")
            expect("Desk", 42, True)
            phones = create("Headphones")
            output("pactl", "set-default-sink", "Headphones")
            expect("Headphones")
            output("wpctl", "set-volume", phones, "65%")
            expect("Headphones", 65)
            play("paplay", "Headphones")
            play("pw-play", "Headphones")
            output("pw-cli", "destroy", phones)
            expect("Desk", 42, True)
            output("wpctl", "set-mute", desk, "0")
            expect("Desk", 42)
        unavailable("pactl", "info")
        with service(provider, "wireplumber", "-p", "policy"):
            with service(provider, "pipewire-pulse"):
                # Policy can restore node properties after the node first appears.
                expect("Desk")
                output("wpctl", "set-volume", desk, "55%")
                output("wpctl", "set-mute", desk, "0")
                expect("Desk", 55)
                play("paplay", "Desk")
    unavailable("pactl", "info")
    unavailable("wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@")
    with service(provider, "pipewire"):
        wait("PipeWire restart", lambda: output("pw-cli", "info", "0"))
        with service(provider, "wireplumber", "-p", "policy"), service(provider, "pipewire-pulse"):
            wait("Pulse restart", lambda: output("pactl", "info"))
            fresh = create("Replacement")
            expect("Replacement")
            output("wpctl", "set-volume", fresh, "35%")
            expect("Replacement", 35)
            play("pw-play", "Replacement")


if __name__ == "__main__":
    if (not __debug__ or not os.getuid() or os.getpid() > 5
            or Path(__file__) != Path("/check/audio.py") or Path("/dev/snd").exists()):
        raise SystemExit("Run the trial_audio test in its isolated namespace")
    run()
