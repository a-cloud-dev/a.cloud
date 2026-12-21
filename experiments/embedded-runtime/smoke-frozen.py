#!/usr/bin/env python3
"""Build once, load independently compiled component packages into one host."""

import hashlib
import os
from pathlib import Path
import select
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent
os.chdir(ROOT)
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
os.environ["CARGO_TARGET_DIR"] = str(TARGET)
GUEST_DIR = TARGET / "wasm32-wasip2" / "debug"
HOST = TARGET / "debug" / "frozen_host"


def cargo(*args):
    subprocess.run(["cargo", "build", "--locked", *args], check=True)


def guest(*args):
    cargo("--target", "wasm32-wasip2", *args)


def manifest(root, id_, edge, provider, consumer):
    file = root / (id_ + ".tsv")
    file.write_text("\t".join((*edge, str(provider), str(consumer))) + "\n")
    return file


def recv(process):
    assert process.stdout is not None
    if not select.select([process.stdout], [], [], 45)[0]:
        raise RuntimeError("no response from frozen host")
    line = process.stdout.readline()
    if not line:
        raise RuntimeError(f"frozen host exited: {process.poll()}")
    return line.rstrip("\n ")


def expect(process, expected, *args):
    assert process.stdin is not None
    process.stdin.write("\t".join(map(str, args)) + "\n")
    process.stdin.flush()
    got = recv(process)
    if got != expected:
        raise AssertionError(f"{args}: expected {expected!r}, got {got!r}")
    print(" ".join(map(str, args[:2])), "=>", got, flush=True)


def run(process, root):
    first = ("first-provider", "first-consumer", "suite-fixture:projects/lookup@0.1.0")
    second = ("second-provider", "second-consumer", "vendor:catalog/inventory@2.3.1")
    guest("-p", "acloud-projects-provider-canary", "-p", "acloud-projects-consumer-canary")
    one = manifest(
        root, "one", first, GUEST_DIR / "acloud_projects_provider_canary.wasm",
        GUEST_DIR / "acloud-projects-consumer-canary.wasm",
    )
    expect(process, "DENIED capability not approved", "load", "one", one)
    expect(process, "OK", "grant", *first)
    expect(process, "OK", "load", "one", one)
    expect(process, "200 Projects provider canary", "call", "one", "/7")
    assert process.poll() is None

    # Compile a previously unknown interface, with the original host already running.
    guest("-p", "vendor-catalog-provider-canary", "-p", "vendor-catalog-consumer-canary")
    output = GUEST_DIR / "vendor_catalog_provider_canary.wasm"
    provider = root / "provider.wasm"
    shutil.copyfile(output, provider)
    consumer = GUEST_DIR / "vendor-catalog-consumer-canary.wasm"
    two = manifest(root, "two", second, provider, consumer)
    expect(process, "DENIED capability not approved", "load", "two", two)
    expect(process, "OK", "grant", *second)

    wrong_version = (*second[:2], "vendor:catalog/inventory@2.3.0")
    wrong_id = manifest(root, "wrong-version", wrong_version, provider, consumer)
    expect(process, "OK", "grant", *wrong_version)
    expect(process, "DENIED provider does not export the approved exact interface", "load", "wrong-version", wrong_id)

    guest("-p", "vendor-catalog-provider-canary", "--features", "wrong-shape")
    incorrect = manifest(root, "wrong-shape", second, output, consumer)
    expect(process, "DENIED component interface shape mismatch", "load", "wrong-shape", incorrect)

    expect(process, "OK", "load", "two", two)
    expect(process, "200 lamp:1599", "call", "two", "/lamp")
    expect(process, "404", "call", "two", "/chair")
    expect(process, "200 Projects provider canary", "call", "one", "/7")

    expect(process, "OK", "revoke", *second)
    expect(process, "DENIED capability not approved at dispatch", "call", "two", "/lamp")
    expect(process, "200 Projects provider canary", "call", "one", "/7")
    expect(process, "OK", "grant", *second)
    expect(process, "200 lamp:1599", "call", "two", "/lamp")

    expect(process, "OK", "disable", "one")
    expect(process, "DENIED workload disabled", "call", "one", "/7")
    expect(process, "200 lamp:1599", "call", "two", "/lamp")
    expect(process, "OK", "disable", "two")


def main():
    cargo("--bin", "frozen_host")
    host_bytes = HOST.read_bytes()
    for literal in (b"suite-fixture:projects/lookup", b"vendor:catalog/inventory", b"Projects provider canary", b"lamp:1599"):
        assert literal not in host_bytes, f"business fixture leaked into host: {literal!r}"
    before = hashlib.sha256(host_bytes).hexdigest()
    del host_bytes
    with tempfile.TemporaryDirectory() as workdir:
        process = subprocess.Popen([HOST], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        assert process.stdin is not None
        try:
            assert recv(process) == f"READY {process.pid}"
            run(process, Path(workdir))
            assert process.poll() is None
            assert hashlib.sha256(HOST.read_bytes()).hexdigest() == before
            process.stdin.close()
            assert process.wait(timeout=45) == 0
            print(f"PASS: both independently compiled interfaces ran in PID {process.pid}; unchanged host SHA-256 {before}")
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()


if __name__ == "__main__":
    main()
