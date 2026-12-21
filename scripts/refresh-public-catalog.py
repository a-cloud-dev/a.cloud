#!/usr/bin/env python3
"""Build a browse-only Pages snapshot from verified, immutable public sources."""
import concurrent.futures
import json
import os
import re
import subprocess
import tempfile
import tomllib
import urllib.error
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import urlparse
from xml.etree import ElementTree

REGISTRY = "159e30bc3d7e617a9a96d4dbffbbf380e8eb62cc"
PLUGINS = "a167c0cc7ff23aeeaa199f2c5728eac5faf95038"
LIGHTHOUSE_PLUGINS = tomllib.loads((Path(__file__).resolve().parents[1] / "plugins/lighthouse.lock").read_text())["commit"]
LIGHTHOUSE_IDS = {"forms", "github-projects", "paperless-ngx"}
# Match the official registry trust root in migration 1018. Never trust a key
# solely because it is advertised by a downloaded index.
ED25519_KEY = "4fbe307623e688eea1a533d7ec78e674064e54e0e3ce5c3a33103e1392fcad57"
RAW = "https://raw.githubusercontent.com/a-cloud-dev/"
CODE = "https://github.com/a-cloud-dev/"
LIMIT = 2 * 1024 * 1024
ID = re.compile(r"[a-z0-9][a-z0-9-]{0,62}")
MEDIA = re.compile(r"(?:[a-zA-Z0-9_-]+/)*[a-zA-Z0-9_.-]+\.(?:png|webp|svg|jpe?g|mp4|webm)")


def get(url, *, optional=False):
    local_checkout = os.environ.get("CATALOG_PLUGINS_CHECKOUT")
    plugin_prefix = f"{RAW}plugins/{PLUGINS}/"
    lighthouse_prefix = f"{RAW}plugins/{LIGHTHOUSE_PLUGINS}/"
    revision = PLUGINS
    if url.startswith(lighthouse_prefix):
        plugin_prefix = lighthouse_prefix
        revision = LIGHTHOUSE_PLUGINS
    if local_checkout and url.startswith(plugin_prefix):
        relative = url.removeprefix(plugin_prefix)
        process = subprocess.run(["git", "-C", local_checkout, "show", f"{revision}:{relative}"],
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if optional and process.returncode:
            return None
        process.check_returncode()
        if len(process.stdout) > LIMIT:
            raise ValueError(f"Oversized metadata or media: {relative}")
        return process.stdout
    request = urllib.request.Request(url, headers={"User-Agent": "a.cloud Pages catalog"})
    try:
        with urllib.request.urlopen(request, timeout=25) as response:
            data = response.read(LIMIT + 1)
    except urllib.error.HTTPError as error:
        if optional and error.code == 404:
            return None
        raise
    if len(data) > LIMIT:
        raise ValueError(f"Oversized metadata: {url}")
    return data


def verify(index, signature):
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        # Standard DER SubjectPublicKeyInfo prefix for an Ed25519 public key.
        (root / "trusted.der").write_bytes(bytes.fromhex("302a300506032b6570032100" + ED25519_KEY))
        (root / "index.json").write_bytes(index)
        (root / "signature").write_bytes(bytes.fromhex(signature.decode("ascii").strip()))
        subprocess.run(["openssl", "pkeyutl", "-verify", "-pubin", "-rawin", "-keyform", "DER",
                        "-inkey", str(root / "trusted.der"), "-in", str(root / "index.json"),
                        "-sigfile", str(root / "signature")], check=True, stdout=subprocess.DEVNULL)


def registry_media(url):
    prefix = f"{RAW}registry/main/"
    if not isinstance(url, str) or not url.startswith(prefix):
        return None
    path = url.removeprefix(prefix)
    if not MEDIA.fullmatch(path):
        return None
    return f"{RAW}registry/{REGISTRY}/{path}"


def entry(package):
    plugin = package["id"]
    if not ID.fullmatch(plugin):
        raise ValueError(f"Invalid extension id: {plugin}")
    source_raw = f"{RAW}plugins/{PLUGINS}/plugins/{plugin}/"
    source_web = f"{CODE}plugins/tree/{PLUGINS}/plugins/{plugin}"
    lighthouse = plugin in LIGHTHOUSE_IDS
    if lighthouse:
        source_raw = f"{RAW}plugins/{LIGHTHOUSE_PLUGINS}/plugins/{plugin}/"
        source_web = f"{CODE}plugins/tree/{LIGHTHOUSE_PLUGINS}/plugins/{plugin}"
    manifest_content = get(source_raw + "plugin.toml", optional=True)
    manifest = tomllib.loads(manifest_content.decode("utf-8")) if manifest_content else {}
    if manifest and manifest.get("id") != plugin:
        raise ValueError(f"Manifest does not match signed ID: {plugin}")

    def preview(path):
        return source_raw + path if isinstance(path, str) and MEDIA.fullmatch(path) else None

    raw_notes = package.get("changelog") or manifest.get("changelog", [])
    notes = [release for release in raw_notes if str(release.get("version")) == package["version"]]
    docs = source_web if manifest else f"{CODE}registry/blob/{REGISTRY}/index.json"
    signed_media = package.get("media") or {}
    icon = registry_media(signed_media.get("icon")) or preview(manifest.get("icon")) or registry_media(package.get("iconUrl"))
    shots = list(filter(None, (registry_media(path) for path in signed_media.get("screenshots", []))))
    shots = shots or [preview(path) for path in manifest.get("screenshots", [])] or [registry_media(path) for path in package.get("screenshots", [])]
    video = registry_media(signed_media.get("video")) or preview(manifest.get("video")) or registry_media(package.get("videoUrl"))
    return {
        "id": plugin,
        "name": package["name"],
        "version": package["version"],
        "description": package.get("description", ""),
        "descriptions": package.get("descriptions") or manifest.get("descriptions", {}),
        "category": package.get("category", "productivity"),
        "author": package.get("author", ""),
        "icon": icon,
        "screenshots": list(filter(None, shots)),
        "video": video,
        "previewFromSource": bool(manifest and manifest.get("version") != package["version"]),
        "notes": notes,
        "notesUrl": f"{source_web}/CHANGELOG.md" if manifest and not lighthouse else None,
        "docsUrl": docs,
    }


def safe_svg(data):
    # Mirror only passive artwork onto the Pages origin. No scripts, links,
    # styles, foreign content, filters or external SVG resources.
    if b"<!DOCTYPE" in data.upper() or b"<!ENTITY" in data.upper():
        raise ValueError("SVG declaration is not supported")
    namespace = "{http://www.w3.org/2000/svg}"
    root = ElementTree.fromstring(data)
    if root.tag != namespace + "svg":
        raise ValueError("Not an SVG root")
    tags = set("svg g title desc path circle ellipse line polyline polygon rect defs linearGradient radialGradient stop".split())
    attributes = set("""viewBox width height x y x1 y1 x2 y2 rx ry r cx cy fx fy points d id transform
        fill fill-rule fill-opacity stroke stroke-width stroke-linecap stroke-linejoin stroke-opacity
        stroke-dasharray stroke-dashoffset stroke-miterlimit opacity offset stop-color stop-opacity
        gradientUnits gradientTransform preserveAspectRatio role aria-hidden aria-label""".split())
    for item in root.iter():
        if not item.tag.startswith(namespace) or item.tag.removeprefix(namespace) not in tags:
            raise ValueError(f"{item.tag} is not passive brand art")
        for key, value in item.attrib.items():
            if key not in attributes or ("url(" in value.lower() and not re.fullmatch(r"url\(#[a-zA-Z0-9_-]+\)", value)):
                raise ValueError(f"{key} is not a supported SVG presentation attribute")
            if key in {"fill", "stroke"} and value.lower() == "currentcolor":
                item.set(key, "#5269B1")
    ElementTree.register_namespace("", namespace)
    return ElementTree.tostring(root, encoding="utf-8")


def public_media(url):
    data = get(url)
    suffix = Path(urlparse(url).path).suffix
    if suffix == ".svg":
        return safe_svg(data)
    valid = {
        ".png": data.startswith(bytes.fromhex("89504e470d0a1a0a")),
        ".webp": data.startswith(b"RIFF") and data[8:12] == b"WEBP",
        ".jpg": data.startswith(b"\xff\xd8\xff"),
        ".jpeg": data.startswith(b"\xff\xd8\xff"),
        ".mp4": data[4:8] == b"ftyp",
        ".webm": data.startswith(bytes.fromhex("1a45dfa3")),
    }
    if not valid.get(suffix):
        raise ValueError(f"Unexpected media content: {url}")
    return data


def mirror(entries, output):
    jobs = {}
    for package in entries:
        slug = package["id"]
        for field in ("icon", "video", "screenshots"):
            values = package[field] if field == "screenshots" else [package[field]]
            local_paths = []
            for index, src in enumerate(values):
                if not src:
                    continue
                ext = Path(urlparse(src).path).suffix
                destination = f"media/{slug}/{field}-{index}{ext}"
                jobs[destination] = src
                local_paths.append(destination)
            package[field] = local_paths if field == "screenshots" else (local_paths[0] if local_paths else None)
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        results = list(pool.map(public_media, jobs.values()))
    for name, data in zip(jobs, results):
        destination = output / name
        destination.parent.mkdir(exist_ok=True, parents=True)
        destination.write_bytes(data)
    # This subtree is generated. Remove assets no longer referenced by the
    # snapshot, but only after every replacement was fetched and validated.
    for stale in (output / "media").glob("*/*"):
        if stale.is_file() and stale.relative_to(output).as_posix() not in jobs:
            stale.unlink()


def main():
    source = f"{RAW}registry/{REGISTRY}/index.json"
    index, signature = get(source), get(source + ".sig")
    verify(index, signature)
    registry = json.loads(index)
    if registry.get("version") != 1 or registry.get("public_key_ed25519") != ED25519_KEY:
        raise ValueError("Unexpected registry format or key")
    with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
        entries = list(pool.map(entry, registry["packages"]))
    if not entries or len({package["id"] for package in entries}) != len(entries):
        raise ValueError("Expected distinct published extension IDs")
    snapshot = {
        "registry": f"{CODE}registry/blob/{REGISTRY}/index.json",
        "registryDate": datetime.fromtimestamp(registry["generated_at"], timezone.utc).date().isoformat(),
        "plugins": f"{CODE}plugins/tree/{PLUGINS}/plugins",
        "extensions": sorted(entries, key=lambda package: (package["name"].casefold(), package["id"])),
    }
    output = Path(__file__).resolve().parents[1] / "site" / "catalog" / "data.json"
    mirror(entries, output.parent)
    output.write_text(json.dumps(snapshot, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Verified signature and generated {len(entries)} published entries: {output}")


if __name__ == "__main__":
    main()
