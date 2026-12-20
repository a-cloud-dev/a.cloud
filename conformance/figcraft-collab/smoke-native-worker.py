import io
import json
import os
from pathlib import Path
import select
import struct
import subprocess
import sys
import zipfile


def integer(value):
    out = bytearray()
    while value >= 128:
        out.append((value & 127) | 128)
        value >>= 7
    out.append(value)
    return bytes(out)


def string(value):
    encoded = value.encode()
    return integer(len(encoded)) + encoded


def hello():
    return b"\x01\x00\x02" + b"".join(
        string(s) for s in ("drive", "host-managed", "Untrusted", "#000000", "")
    ) + b"\x00"


def rename(seq, name):
    return (
        b"\x01\x01" + integer(seq) + integer(1) + integer(1)
        + b"\x03\x00" + string(json.dumps(name))
    )


class Worker:
    def __init__(self, path):
        self.p = subprocess.Popen(
            [path], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, bufsize=0,
        )

    def read(self, length):
        out = bytearray()
        while len(out) < length:
            assert select.select([self.p.stdout], [], [], 10)[0], "worker reply timed out"
            block = os.read(self.p.stdout.fileno(), length - len(out))
            if not block:
                assert False, self.p.stderr.read().decode(errors="replace")
            out.extend(block)
        return bytes(out)

    def call(self, op, *parts, **fields):
        header = json.dumps(dict(op=op, parts=list(map(len, parts)), **fields)).encode()
        record = struct.pack(">I", len(header)) + header + b"".join(parts)
        self.p.stdin.write(record)
        self.p.stdin.flush()
        length = struct.unpack(">I", self.read(4))[0]
        assert 0 < length <= 4096
        reply = json.loads(self.read(length))
        return reply, [self.read(amount) for amount in reply["parts"]]

    def close(self):
        self.p.stdin.close()
        if self.p.wait(timeout=10) != 0:
            raise RuntimeError(self.p.stderr.read().decode(errors="replace"))


def run(worker, sample):
    proc = Worker(worker)
    info, _ = proc.call("init", sample, b"")
    assert info["status"] == "ready"
    malformed, _ = proc.call("join", b"bad", role="edit", name="Editor")
    assert malformed["code"] == "join_refused", malformed
    editor, _ = proc.call("join", hello(), role="edit", name="Editor")
    viewer, _ = proc.call("join", hello(), role="view", name="Viewer")
    assert editor["status"] == viewer["status"] == "ready"
    denied, _ = proc.call("receive", rename(0, "Never persisted"), peer=viewer["peer"])
    assert denied["code"] == "peer_frame_refused", denied
    denied, _ = proc.call("receive", b"malformed", peer=editor["peer"])
    assert denied["code"] == "peer_frame_refused", denied
    pending, parts = proc.call("receive", rename(0, "Verified checkpoint"), peer=editor["peer"])
    assert pending["status"] == "pending" and pending["seq"] == 1, pending
    native, state, journal = parts
    assert native and state and journal and "deliveries" not in pending
    assert not select.select([proc.p.stdout], [], [], 0.1)[0], "ACK before commit"
    with zipfile.ZipFile(io.BytesIO(native)) as file:
        assert json.loads(file.read("document.json"))["name"] == "Verified checkpoint"
    ready, messages = proc.call("commit")
    assert ready["status"] == "ready" and messages, ready
    assert any(item["to"] in ("all", "others") for item in ready["deliveries"]), ready
    proc.close()

    recovered = Worker(worker)
    ready, _ = recovered.call("init", native, state)
    assert ready["status"] == "ready"
    editor, _ = recovered.call("join", hello(), role="edit", name="Reconnected")
    pending, second = recovered.call("receive", rename(1, "Next checkpoint"), peer=editor["peer"])
    assert pending["status"] == "pending" and pending["seq"] == 2, pending
    with zipfile.ZipFile(io.BytesIO(second[0])) as file:
        assert json.loads(file.read("document.json"))["name"] == "Next checkpoint"
    recovered.close()
    print("IPC worker: malformed/read-only refusal, ACK fence, native archives and restart verified")


if __name__ == "__main__":
    run(sys.argv[1], Path(sys.argv[2]).read_bytes())
