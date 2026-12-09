"""Build the portal documentation from the reviewed Git inventory."""
import argparse
import hashlib
import html
import json
import posixpath
import re
import shutil
import subprocess
import sys
import tempfile
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import quote, unquote, urljoin, urlsplit, urlunsplit

from publisher import write_manifest


HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
SITE = "https://feam.613202690.xyz/docs/"
REPO = "https://github.com/STRK-Solutions/Feather-Mesh"
DOCUMENTS = {".md", ".mdx", ".rst", ".adoc", ".pdf", ".docx", ".ipynb"}
MEDIA = {".png", ".svg", ".jpg", ".jpeg", ".webp", ".gif"}
MANIFEST = HERE / "publication.json"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT).decode()


def inventory(manifest):
    files = set(git("ls-files", "-z").split("\0")) - {""}
    pages = {source: slug + ".md" for group in manifest["sections"].values()
             for source, slug in group.items()}
    mapping = {**pages, **manifest["downloads"]}
    accounted = set(mapping) | set(manifest["excluded"])
    candidates = {p for p in files if Path(p).suffix.lower() in DOCUMENTS | MEDIA}
    missing = candidates - accounted
    stale = accounted - files
    if missing or stale or len(set(mapping.values())) != len(mapping):
        raise ValueError(f"Publication inventory mismatch: missing={sorted(missing)}, stale={sorted(stale)}; check unique destinations")
    return files, pages, mapping


def rewrite(source, dest, value, mapping, files, sha, external):
    url = urlsplit(html.unescape(value.strip("<>")))
    gh = "/STRK-Solutions/Feather-Mesh/"
    if url.netloc == "github.com" and url.path.startswith((gh + "blob/main/", gh + "tree/main/")):
        target = unquote(url.path.split("/main/", 1)[1])
    elif url.scheme or url.netloc:
        external.add(value)
        return value
    elif not url.path:
        return value
    else:
        target = posixpath.normpath(posixpath.join(posixpath.dirname(source), unquote(url.path)))
    if target not in mapping and target.rstrip("/") + "/README.md" in mapping:
        target = target.rstrip("/") + "/README.md"
    if target in mapping:
        path = quote(posixpath.relpath(mapping[target], posixpath.dirname(dest) or "."))
        return urlunsplit(("", "", path, url.query, url.fragment))
    if target in files:
        kind = "blob"
    elif any(p.startswith(target.rstrip("/") + "/") for p in files) or target == ".":
        kind = "tree"
    else:
        raise ValueError(f"{source}: unresolved repository link {value}")
    result = f"{REPO}/{kind}/{sha}/{quote(target)}"
    result = urlunsplit((*urlsplit(result)[:3], url.query, url.fragment))
    external.add(result)
    return result


# Rewrite source links before MkDocs resolves staged page URLs. Preserve code examples.
INLINE = re.compile(r'(\]\()(<[^>]+>|[^()\s]+)(?=[\s)])')
REFERENCE = re.compile(r'^(\s{0,3}\[[^\]]+\]:\s*)(<[^>]+>|\S+)')
ATTRIBUTE = re.compile(r'((?:src|href)=["\'])([^"\']+)(?=["\'])')
FENCE = re.compile(r"^\s*(" + chr(96) + r"{3,}|~{3,})")


def stage_text(text, convert, dest):
    result = []
    fence = ""
    for line in text.splitlines(keepends=True):
        marker = FENCE.match(line)
        if marker:
            token = marker[1]
            if not fence:
                fence = token
            elif token.startswith(fence):
                fence = ""
        elif not fence:
            def replace(match):
                value = convert(match[2])
                if pattern is ATTRIBUTE and not urlsplit(value).scheme and not value.startswith(("#", "/")):
                    value = "/docs/" + posixpath.normpath(posixpath.join(posixpath.dirname(dest), value))
                return match[1] + value
            for pattern in (INLINE, REFERENCE, ATTRIBUTE):
                line = pattern.sub(replace, line)
        result.append(line)
    return "".join(result)


class PageLinks(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = set()
        self.links = []

    def handle_starttag(self, tag, attrs):
        values = dict(attrs)
        if values.get("id"):
            self.ids.add(values["id"])
        for key in ("href", "src"):
            if values.get(key):
                self.links.append(values[key])


def crawl(site):
    pages = {}
    for path in site.rglob("*.html"):
        parsed = PageLinks()
        parsed.feed(path.read_text())
        pages[path] = parsed
    for path, page in pages.items():
        url = SITE + path.relative_to(site).as_posix()
        for link in page.links:
            target = urlsplit(urljoin(url, link))
            if target.netloc != urlsplit(SITE).netloc or target.scheme not in ("http", "https"):
                continue
            if not target.path.startswith("/docs/"):
                continue  # Explicit participant portal links outside the documentation.
            local = site / unquote(target.path.removeprefix("/docs/"))
            if local.is_dir():
                local /= "index.html"
            if not local.is_file() or (target.fragment and local in pages
                                       and unquote(target.fragment) not in pages[local].ids):
                raise ValueError(f"{path.relative_to(site)}: broken rendered link {link}")


def externalize_scripts(site):
    # Material emits inline boot scripts. Serve identical bytes as same-origin files under the portal CSP.
    pattern = re.compile(r"<script([^>]*)>(.*?)</script>", re.S | re.I)
    folder = site / "assets" / "bootstrap"
    folder.mkdir(parents=True)
    for path in site.rglob("*.html"):
        def script(match):
            attrs, body = match.groups()
            if not body.strip() or re.search(r'\btype=["\']application/(?:ld\+)?json', attrs):
                return match[0]
            if re.search(r"\bsrc\s*=", attrs):
                raise ValueError("Unexpected inline content on external script")
            name = hashlib.sha256(body.encode()).hexdigest() + ".js"
            (folder / name).write_text(body)
            return f'<script{attrs} src="/docs/assets/bootstrap/{name}"></script>'
        path.write_text(pattern.sub(script, path.read_text()))


def build(output):
    import yaml
    manifest = json.loads(MANIFEST.read_text())
    files, pages, mapping = inventory(manifest)
    sha = git("rev-parse", "HEAD").strip()
    config = yaml.safe_load((HERE / "mkdocs.yml").read_text())
    coverage = []
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        docs, site = work / "docs", work / "site"
        for source, dest in mapping.items():
            target = docs / dest
            target.parent.mkdir(parents=True, exist_ok=True)
            refs = set()
            if source in pages:
                def convert(value):
                    return rewrite(source, dest, value, mapping, files, sha, refs)
                target.write_text(stage_text((ROOT / source).read_text(), convert, dest))
            else:
                shutil.copyfile(ROOT / source, target)
            route = dest.removesuffix(".md") + "/" if source in pages else dest
            coverage.append(dict(source=source, url="/docs/" + ("" if route == "index/" else route),
                                 audience="signed-in participants", external=sorted(refs)))
        nav = [{name: [pages[source] for source in group]} for name, group in manifest["sections"].items()]
        links = [f"- [{Path(src).name}](../{dest})" for src, dest in manifest["downloads"].items()]
        (docs / "resources").mkdir()
        (docs / "resources/downloads.md").write_text("# Project downloads\n\n" + "\n".join(links))
        nav.append({"Resources": ["resources/downloads.md"]})
        config.update(nav=nav, site_url=SITE, docs_dir=str(docs), site_dir=str(site),
                      copyright=f"Documentation revision {sha}")
        cfg = work / "mkdocs.yml"
        cfg.write_text(yaml.safe_dump(config, sort_keys=False))
        subprocess.run([sys.executable, "-m", "mkdocs", "build", "--strict", "-f", str(cfg)], check=True)
        externalize_scripts(site)
        crawl(site)
        (site / "coverage.json").write_text(json.dumps(dict(commit=sha, sources=coverage,
                                                            excluded=manifest["excluded"]), indent=2))
        write_manifest(site)
        output.mkdir(parents=True, exist_ok=True)
        # Only replace the generated site directory owned by this build entry point.
        if output.exists() and any(output.iterdir()):
            if not (output / "coverage.json").is_file():
                raise ValueError(f"Refusing to replace unrecognized directory {output}")
            shutil.rmtree(output)
        shutil.copytree(site, output, dirs_exist_ok=True)
        print(f"Validated {len(pages)} canonical pages and {len(mapping)-len(pages)} downloads for {sha}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=HERE / "site")
    build(parser.parse_args().output)
