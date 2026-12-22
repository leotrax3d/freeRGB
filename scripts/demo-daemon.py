#!/usr/bin/env python3
"""Development proxy: shows a full desk of simulated devices to a freeRGB GUI.

Forwards every call to a real freergbd (started with --no-hardware) and
replaces only device and sensor lists, so nothing here can touch hardware.

  XDG_RUNTIME_DIR=/tmp/real  freergbd --no-hardware --virtual-device --no-modules
  scripts/demo-daemon.py /tmp/real/freergb.sock /tmp/demo/freergb.sock
  XDG_RUNTIME_DIR=/tmp/demo  freergb-gui-slint
"""
import json, math, os, socket, sys, threading, time

REAL, DEMO = sys.argv[1:3]
START = time.time()


def device(id, name, vendor, kind, leds, x, y, w, h):
    return {"info": {"id": id, "name": name, "vendor": vendor, "kind": kind, "usb_vid": None, "usb_pid": None,
                     "serial": None, "firmware": None},
            "status": "Connected", "brightness": 1.0, "region": {"x": x, "y": y, "w": w, "h": h},
            "leds": leds, "frames": 0, "dropped": 0, "last_error": None, "sensors": []}


DEVICES = [
    device("demo:keyboard", "K70 CORE", "Corsair", "Keyboard", 104, 0.02, 0.45, 0.42, 0.5),
    device("demo:mouse", "Viper Mini", "Razer", "Mouse", 3, 0.48, 0.5, 0.08, 0.35),
    device("demo:fans", "iCUE LINK Hub", "Corsair", "FanHub", 60, 0.6, 0.05, 0.38, 0.35),
    device("demo:ram", "Vengeance RGB", "Corsair", "Memory", 16, 0.62, 0.5, 0.1, 0.45),
    device("demo:strip", "ARGB header", "ASUS", "LightingController", 42, 0.02, 0.05, 0.54, 0.2),
]
BY_ID = {d["info"]["id"]: d for d in DEVICES}


def wave(base, swing, period):
    return round(base + swing * math.sin((time.time() - START) / period), 1)


def sensors():
    rows = [("cpu", "CPU", "°C", wave(52, 9, 11)), ("gpu", "GPU", "°C", wave(47, 6, 17)),
            ("liquid", "Liquid", "°C", wave(31, 1.5, 40)), ("fan1", "Fan 1", "RPM", round(wave(920, 90, 11))),
            ("fan2", "Fan 2", "RPM", round(wave(940, 80, 11))), ("pump", "Pump", "RPM", round(wave(2310, 25, 7)))]
    return [{"id": i, "name": n, "unit": u, "value": v, "age_ms": 200} for i, n, u, v in rows]


def forward(line):
    with socket.socket(socket.AF_UNIX) as s:
        s.connect(REAL)
        s.sendall(line)
        return s.makefile("rb").readline()


def handle(conn):
    with conn:
        line = conn.makefile("rb").readline()
        request = json.loads(line)
        method, params, result = request["method"], request.get("params") or {}, None
        if method == "devices.list":
            BY_ID["demo:fans"]["sensors"] = sensors()
            result = DEVICES
        elif method == "monitoring.sensors.list":
            result = [{"provider": "devices", "device_id": "demo:fans", "device_name": "iCUE LINK Hub", "sensor": s}
                      for s in sensors()]
        elif method == "devices.set_brightness" and params["id"] in BY_ID:
            BY_ID[params["id"]]["brightness"] = params["value"]
            result = True
        elif method == "devices.set_region" and params["id"] in BY_ID:
            BY_ID[params["id"]]["region"] = {k: params[k] for k in "xywh"}
            result = True
        if result is None:
            conn.sendall(forward(line))
        else:
            conn.sendall(json.dumps({"jsonrpc": "2.0", "id": request["id"], "result": result}).encode() + b"\n")


if os.path.exists(DEMO):
    os.remove(DEMO)
with socket.socket(socket.AF_UNIX) as server:
    server.bind(DEMO)
    server.listen(32)
    while True:
        threading.Thread(target=handle, args=(server.accept()[0],), daemon=True).start()
