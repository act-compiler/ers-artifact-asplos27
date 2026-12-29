"""Serves one policy model over a unix socket, as newline-delimited JSON.

A request holds the `StateTensors` of an e-graph, its response one logit per rule.
"""

import argparse
import collections
import errno
import hashlib
import json
import os
import socket
import threading
import traceback

import torch
from torch_geometric.data import Batch

from drs_train.graph import graph_from_tensors
from drs_train.model import PolicyModel, load_model

CACHED_RESPONSES = 4096
LISTEN_BACKLOG = 16


@torch.no_grad()
def forward_one(model: PolicyModel, device: str, tensors: dict) -> list[float]:
    batch = Batch.from_data_list([graph_from_tensors(tensors)]).to(device)
    return model(batch)[0].tolist()


class ResponseCache:
    """LRU cache of the responses, by request."""

    def __init__(self) -> None:
        self._entries: collections.OrderedDict[bytes, bytes] = collections.OrderedDict()
        self._lock = threading.Lock()

    @staticmethod
    def _key(line: bytes) -> bytes:
        return hashlib.blake2b(line, digest_size=16).digest()

    def get(self, line: bytes) -> bytes | None:
        key = self._key(line)
        with self._lock:
            response = self._entries.get(key)
            if response is not None:
                self._entries.move_to_end(key)
            return response

    def put(self, line: bytes, response: bytes) -> None:
        key = self._key(line)
        with self._lock:
            self._entries[key] = response
            self._entries.move_to_end(key)
            while len(self._entries) > CACHED_RESPONSES:
                self._entries.popitem(last=False)


def handle_connection(
    model: PolicyModel,
    device: str,
    conn: socket.socket,
    cache: ResponseCache,
    model_lock: threading.Lock,
) -> None:
    with conn, conn.makefile('rb') as reader:
        for line in reader:
            response = cache.get(line)
            if response is None:
                with model_lock:
                    logits = forward_one(model, device, json.loads(line))
                response = json.dumps(logits).encode() + b'\n'
                cache.put(line, response)
            conn.sendall(response)


def serve_client(*args) -> None:
    try:
        handle_connection(*args)
    except (BrokenPipeError, ConnectionResetError):
        traceback.print_exc()
    except BaseException:
        # sys.exit would end this thread only
        traceback.print_exc()
        os._exit(1)


def socket_is_live(sock_path: str) -> bool:
    """Whether a server still listens on `sock_path`."""
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as probe:
        return probe.connect_ex(sock_path) == 0


def serve(model: PolicyModel, device: str, sock_path: str) -> None:
    if os.path.exists(sock_path):
        if socket_is_live(sock_path):
            raise OSError(errno.EADDRINUSE, 'a live server already uses this socket', sock_path)
        os.remove(sock_path)
    cache = ResponseCache()
    # Request threads take turns on the model
    model_lock = threading.Lock()
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as server:
        server.bind(sock_path)
        server.listen(LISTEN_BACKLOG)
        print(f'drs_train.serve: listening on {sock_path} (device={device})', flush=True)
        while True:
            conn, _ = server.accept()
            args = (model, device, conn, cache, model_lock)
            threading.Thread(target=serve_client, args=args, daemon=True).start()


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--checkpoint', required=True, help='model folder')
    p.add_argument('--sock', required=True, help='unix socket to listen on')
    args = p.parse_args()
    device = 'cuda' if torch.cuda.is_available() else 'cpu'
    serve(load_model(args.checkpoint).to(device), device, args.sock)
