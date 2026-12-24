"""Stands in front of tools/mock-jellyfin: JPEG artwork and a film library with many titles.

python3 tools/large-library.py <port of the mock> <own port> <number of films>
"""

import copy
import http.client
import io
import json
import random
import re
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlencode, urlsplit

from PIL import Image, ImageDraw

MOCK, PORT, FILMS = map(int, sys.argv[1:4])


def artwork(seed, width, height):
    """A landscape that is always the same for one title."""
    dice = random.Random(seed)
    sky = [dice.randint(15, 60) for _ in range(3)]
    glow = [dice.randint(60, 150) for _ in range(3)]
    image = Image.new("RGB", (width, height))
    draw = ImageDraw.Draw(image)
    for y in range(height):
        color = tuple(int(a + (b - a) * y / height) for a, b in zip(sky, glow))
        draw.line((0, y, width, y), color)
    x, y, r = dice.uniform(0.3, 0.7) * width, dice.uniform(0.3, 0.45) * height, width * 0.12
    draw.ellipse((x - r, y - r, x + r, y + r), fill=(255, 213, 34))
    for layer in range(3):
        color = tuple(int(value * (0.55 - 0.16 * layer)) for value in glow)
        top = height * (0.55 + 0.13 * layer)
        ridge = [(width / 9 * i, top - dice.uniform(0, 0.13) * height) for i in range(10)]
        draw.polygon([(0, height), *ridge, (width, height)], fill=color)
    data = io.BytesIO()
    image.save(data, "JPEG", quality=90)
    return data.getvalue()


def original(path):
    return re.sub(r"film\d+-", "", path)


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def answer(self, status, body, kind):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def ask(self, path, body=None):
        skipped = ("host", "connection", "accept-encoding")
        headers = {k: v for k, v in self.headers.items() if k.lower() not in skipped}
        connection = http.client.HTTPConnection("127.0.0.1", MOCK)
        connection.request(self.command, path, body, headers)
        return connection.getresponse()

    def films(self, query):
        start, limit = int(query.get("startindex", 0)), int(query.get("limit", 60))
        kept = {k: v for k, v in query.items() if k not in ("startindex", "limit")}
        some = json.loads(self.ask("/Items?" + urlencode(kept)).read())["Items"]
        items = []
        for number in range(start, min(start + limit, FILMS)):
            item = copy.deepcopy(some[number % len(some)])
            item["Id"] = f"film{number}-{item['Id']}"
            item["Name"] += f" {number + 1}"
            items.append(item)
        return {"Items": items, "TotalRecordCount": FILMS, "StartIndex": start}

    def handle_request(self):
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length) if length else None
        url = urlsplit(self.path)
        query = {k.lower(): v[0] for k, v in parse_qs(url.query).items()}
        image = re.match(r"/Items/([^/]+)/Images/(\w+)", url.path)
        if image:
            upright = image[2] == "Primary"
            wanted = query.get("fillwidth") or query.get("maxwidth") or query.get("width")
            width = min(int(wanted or 600), 1280)
            height = width * 3 // 2 if upright else width * 9 // 16
            return self.answer(200, artwork(image[1], width, height), "image/jpeg")
        many = "Movie" in query.get("includeitemtypes", "") and "parentid" in query
        if url.path == "/Items" and many and "searchterm" not in query:
            return self.answer(200, json.dumps(self.films(query)).encode(), "application/json")

        reply = self.ask(original(self.path), body)
        self.send_response(reply.status)
        for name, value in reply.getheaders():
            if name.lower() not in ("transfer-encoding", "connection", "date", "server"):
                self.send_header(name, value)
        self.send_header("Connection", "close")
        self.end_headers()
        self.close_connection = True
        try:
            while data := reply.read(65536):
                self.wfile.write(data)
        except OSError:
            pass  # A player stops reading whenever it likes.

    do_GET = do_POST = do_DELETE = do_HEAD = handle_request


ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
