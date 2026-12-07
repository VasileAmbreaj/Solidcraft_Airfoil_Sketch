#!/usr/bin/env python3
"""Minimal SolidCraft control-channel client (one JSON line per request)."""
import json
import socket
import sys
from pathlib import Path

CONTROL = Path.home() / ".local/share/solidcraft/control"
PORT = int((CONTROL / "current.port").read_text().strip())
TOKEN = (CONTROL / f"{PORT}.token").read_text().strip()


class Client:
    def __init__(self):
        self.sock = socket.create_connection(("127.0.0.1", PORT), timeout=30)
        self.file = self.sock.makefile("rwb")
        self.next_id = 1

    def send(self, method, params=None, token=False):
        req = {"id": self.next_id, "method": method, "params": params or {}}
        if token:
            req["token"] = TOKEN
        self.next_id += 1
        self.file.write((json.dumps(req) + "\n").encode())
        self.file.flush()
        line = self.file.readline()
        if not line:
            raise SystemExit("connection closed")
        return json.loads(line)

    def close(self):
        try:
            self.file.close()
        finally:
            self.sock.close()


def main():
    c = Client()
    try:
        args = sys.argv[1:]
        if not args:
            print(json.dumps(c.send("ui.inspect", token=True), indent=2))
            return
        method = args[0]
        params = json.loads(args[1]) if len(args) > 1 else {}
        print(json.dumps(c.send(method, params, token=True), indent=2))
    finally:
        c.close()


if __name__ == "__main__":
    main()
