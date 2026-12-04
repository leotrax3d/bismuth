"""Bismuth plugin protocol: one JSON line in on stdin, one JSON line out on stdout."""
import json
import random
import sys
import time

msg = json.loads(sys.stdin.readline() or "{}")
if msg.get("action") == "flip" and msg.get("event") == "press":
    print(json.dumps({"title": random.choice(["Heads", "Tails"])}))
elif msg.get("action") == "time":
    print(json.dumps({"title": time.strftime("%S")}))
