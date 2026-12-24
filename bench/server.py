import json
import sys
import time
from functools import lru_cache
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

PORT = 4200
LOG = []


@lru_cache(maxsize=8)
def payload(megabytes, compact=False):
    rows, size, index = [], 0, 0
    target = megabytes * 1024 * 1024
    while size < target:
        row = {
            "id": index,
            "customer": f"Customer {index}",
            "email": f"customer{index}@example.com",
            "total": round(index * 1.37 % 500, 2),
            "status": ("shipped", "pending", "refunded")[index % 3],
            "items": [{"sku": f"SKU-{index % 97:03}", "quantity": index % 5 + 1}],
        }
        text = json.dumps(row)
        rows.append(text)
        size += len(text) + 2
        index += 1
    if compact:
        return ("[" + ",".join(rows) + "]").encode()
    return ("[\n  " + ",\n  ".join(rows) + "\n]").encode()


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        url = urlparse(self.path)
        if url.path == "/log":
            body = json.dumps(LOG).encode()
        elif url.path == "/json":
            query = parse_qs(url.query)
            body = payload(int(query.get("mb", ["1"])[0]), query.get("compact", ["0"])[0] == "1")
        else:
            body = b'{"ok": true}'
        arrived = time.time()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
        if url.path != "/log":
            LOG.append({"path": self.path, "arrived": arrived, "sent": time.time(), "bytes": len(body)})

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    for megabytes in (1, 10, 50):
        payload(megabytes, False)
    print(f"serving on {PORT}", flush=True)
    ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
