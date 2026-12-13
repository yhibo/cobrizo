"""Offline checks for the repository's Markdown links, example index and Cargo pins."""

from pathlib import Path
import re
import tomllib
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[2]
PACKAGE = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]
REPO = PACKAGE["repository"]
BLOB = REPO + "/blob/main/"


def check_links(page: Path) -> None:
    text = page.read_text()
    for link in re.findall(r'\]\(([^)]+)\)|src="([^"]+)"', text):
        url = next(part for part in link if part)
        if page.name == "llms.txt" and not url.startswith(BLOB):
            raise ValueError(f"Noncanonical index URL {url}")
        local = url.startswith(BLOB)
        parts = urlsplit(url.removeprefix(BLOB))
        if parts.scheme or parts.netloc:
            continue
        base = ROOT if local else page.parent
        target = (base / unquote(parts.path)).resolve() if parts.path else page
        if not target.is_relative_to(ROOT) or not target.exists():
            raise ValueError(f"Broken link in {page.name} to {url}")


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


if __name__ == "__main__":
    for page in [*ROOT.glob("*.md"), *(ROOT / "docs").glob("*.md"), ROOT / "llms.txt"]:
        check_links(page)
    if readme_examples(ROOT / "README.md") != readme_examples(ROOT / "README.es.md"):
        raise ValueError("Keep the English and Spanish code examples in sync")
    print("Checked local documentation links, example coverage and Cargo snippets.")
