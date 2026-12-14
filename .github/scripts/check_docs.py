"""Offline checks for the repository's Markdown links, example index and Cargo pins."""

from collections.abc import Iterator
from functools import cache
from html import unescape
from pathlib import Path
import re
import tomllib
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = tomllib.loads((ROOT / "Cargo.toml").read_text())
PACKAGE = MANIFEST["package"]
REPO = PACKAGE["repository"]
BLOB = REPO + "/blob/main/"
INLINE_CODE = re.compile(r"(`+).*?\1")
CUSTOM_ANCHOR = re.compile(r"""<a\b[^>]*?\s(?:name|id)\s*=\s*["']([^"']+)["']""", re.I)
LINK = re.compile(
    r"\]\(\s*(?:<([^>]+)>|([^\s)]+))(?:\s+[^)]*)?\)"
    r"""|(?:src|href)=["']([^"']+)["']"""
)


def markdown_lines(text: str) -> Iterator[tuple[int, str]]:
    """Skip comments and fenced examples without shifting source line numbers."""
    text = re.sub(r"<!--.*?-->", lambda m: "\n" * m[0].count("\n"), text, flags=re.S)
    fence = ""
    for number, line in enumerate(text.splitlines(), 1):
        marker = re.match(r" {0,3}(`{3,}|~{3,})", line)
        if fence:
            if marker and marker[1].startswith(fence) and not line[marker.end():].strip():
                fence = ""
        elif marker:
            fence = marker[1]
        else:
            yield number, line


@cache
def anchors(markdown: str) -> set[str]:
    """GitHub section links for the ATX headings and inline markup used here."""
    headings = set()
    custom = set()
    for _, line in markdown_lines(markdown):
        custom.update(CUSTOM_ANCHOR.findall(INLINE_CODE.sub("", line)))
        title = re.match(r" {0,3}#{1,6}[ \t]+(.+)", line)
        if not title:
            continue
        text = re.sub(r"[ \t]+#+[ \t]*$", "", title[1])
        text = re.sub(r"\[([^]]*)\]\([^)]+\)", r"\1", text)
        text = re.sub(r"(?<!\w)(_+)(.+?)\1(?!\w)", r"\2", text)
        slug = re.sub(r"[^\w -]", "", unescape(text).strip().lower()).replace(" ", "-")
        anchor = slug
        index = 1
        while anchor in headings:
            anchor = f"{slug}-{index}"
            index += 1
        headings.add(anchor)
    return headings | custom


def links(page: Path) -> Iterator[tuple[int, str]]:
    for number, line in markdown_lines(page.read_text()):
        for link in LINK.findall(INLINE_CODE.sub("", line)):
            yield number, next(part for part in link if part)


def check_links(page: Path) -> None:
    for number, url in links(page):
        if page.name == "llms.txt" and not url.startswith(BLOB):
            raise ValueError(f"Noncanonical index URL {url}")
        parts = urlsplit(url.removeprefix(BLOB))
        if parts.scheme or parts.netloc:
            continue
        base = ROOT if url.startswith((BLOB, "/")) else page.parent
        target = (base / unquote(parts.path.lstrip("/"))).resolve() if parts.path else page
        if not target.is_relative_to(ROOT) or not target.exists():
            raise ValueError(f"Broken link in {page.name}:{number} to {url}")
        if parts.fragment and target.suffix.lower() == ".md":
            if unquote(parts.fragment) not in anchors(target.read_text()):
                raise ValueError(f"Broken section link in {page.name}:{number} to {url}")


def readme_examples(page: Path) -> list[str]:
    text = page.read_text()
    examples = {file.stem for file in (ROOT / "examples").glob("*.rs")}
    linked = set(re.findall(r'\]\(examples/(\w+)\.rs\)', text))
    if linked != examples:
        raise ValueError(f"Update {page.name} for examples {linked ^ examples}")
    snippets = re.findall(r"```[^\n]*\n(.*?)```", text, re.S)
    manifest = next(part for part in snippets if part.startswith("[dependencies."))
    git = tomllib.loads(manifest)["dependencies"][PACKAGE["name"]]
    if git["git"] != REPO or not re.fullmatch("[0-9a-f]{40}", git["rev"]):
        raise ValueError(f"Check the Git dependency in {page.name}")
    return snippets


def check_example_tests() -> None:
    """Keep tests declared inside example programs in the default suite."""
    registered = {entry["name"] for entry in MANIFEST.get("example", []) if entry.get("test")}
    for path in (ROOT / "examples").glob("*.rs"):
        if re.search(r"(?m)^\s*#\[(?:tokio::)?test(?:\(.*\))?\]", path.read_text()):
            if path.stem not in registered:
                raise ValueError(f"Enable test = true for example {path.stem}")


if __name__ == "__main__":
    check_example_tests()
    for page in [*ROOT.glob("*.md"), *(ROOT / "docs").glob("*.md"), ROOT / "llms.txt"]:
        check_links(page)
    if readme_examples(ROOT / "README.md") != readme_examples(ROOT / "README.es.md"):
        raise ValueError("Keep the English and Spanish code examples in sync")
    print("Checked local documentation links, example coverage and Cargo snippets.")
