"""The command `xwasser`: checks test reports and says in German what to do."""

import argparse
import fnmatch
import json
import os
import re
import shutil
import sys
import textwrap
from collections import Counter, defaultdict
from collections.abc import Iterator, Sequence

from . import Check, Judgement, Parameters, ReadError, __version__, check, read

SEVERITIES = {
    "duty": "HANDELN",
    "reject": "ABGELEHNT",
    "may-reject": "ABLEHNBAR",
    "note": "HINWEIS",
}
VERDICTS = {
    "exceeded": "überschritten",
    "not-checked": "nicht geprüft",
    "no-limit": "ohne Grenzwert",
    "by-laboratory": "laut Labor",
    "within": "eingehalten",
}
# The same finding is said once; so many of its places are named.
PLACES = 3
CLEAN, FOUND, UNREADABLE, INCOMPLETE = 0, 1, 2, 3


def printable(text: str) -> str:
    """Names of files and elements can hold anything; a terminal must not take them for commands."""
    return re.sub(r"[\x00-\x1f\x7f-\x9f\u200b-\u200f\u2028-\u202e\u2060-\u2069\ufeff]+", " ", text)


def wrapped(label: str, text: str, width: int) -> str:
    start = f"  {label:<16}"
    return textwrap.fill(
        printable(text),
        width,
        initial_indent=start,
        subsequent_indent=" " * len(start),
        break_long_words=False,
        break_on_hyphens=False,
    )


def german(time: str) -> str:
    """`2027-01-12T08:15:00+01:00` as `12.01.2027 08:15`; 00:00 stands for an unknown time."""
    day = re.sub(r"^(\d+)-(\d\d)-(\d\d)T(\d\d:\d\d).*", r"\3.\2.\1 \4", time)
    return day.removesuffix(" 00:00")


def lines(samples: int, result: Check, width: int, everything: bool) -> Iterator[str]:
    """What the check says about one report, but for what no check sees: see `unseen`."""
    same: dict[tuple[str, str], list[str]] = defaultdict(list)
    for finding in result.findings:
        line = f"Zeile {finding.line}, " if finding.line else ""
        place = f"{line}{finding.path or '(Prüfbericht)'}"
        same[SEVERITIES[finding.severity], str(finding)].append(place)
    for (severity, text), places in same.items():
        yield wrapped(severity, text, width)
        shown = len(places) if everything or len(places) <= PLACES + 1 else PLACES
        for place in places[:shown]:
            yield wrapped("", place, width)
        if shown < len(places):
            yield wrapped("", f"und an {len(places) - shown} weiteren Stellen (--all)", width)
    if same:
        yield ""
    results = result.results
    by_sample: dict[int, list[Judgement]] = defaultdict(list)
    for judgement in results:
        by_sample[judgement.sample].append(judgement)
    for number in range(1, samples + 1):
        of_sample = by_sample[number]
        taken = next((f", {german(r.taken_at)}" for r in of_sample if r.taken_at), "")
        yield f"Probe {number}{taken}"
        counts = Counter[str](r.verdict for r in of_sample)
        for verdict, word in VERDICTS.items():
            if not counts[verdict]:
                continue
            if verdict in ("exceeded", "not-checked") or everything:
                for r in of_sample:
                    if r.verdict == verdict:
                        parameter = r.name or "Unbekannter Parameter"
                        code = f" ({r.parameter})" if r.parameter else ""
                        value = f": {r.measured}" if r.measured else ""
                        words = "Anforderung" if verdict == "by-laboratory" else "Grenzwert"
                        limit = f", {words} {r.limit}" if r.limit else ""
                        reason = f". {r.reason}" if r.reason else ""
                        yield wrapped(word, f"{parameter}{code}{value}{limit}{reason}", width)
            else:
                yield wrapped(word, f"{counts[verdict]} (--all zeigt sie)", width)
        yield ""
    totals = Counter[str](r.verdict for r in results)
    summary = ", ".join(
        f"{totals[verdict]} {word}"
        for verdict, word in VERDICTS.items()
        if totals[verdict] or verdict in ("exceeded", "not-checked")
    )
    urgent = sum(f.severity != "note" for f in result.findings)
    if urgent:
        todo = "1 Befund verlangt etwas." if urgent == 1 else f"{urgent} Befunde verlangen etwas."
    else:
        todo = "Nur Hinweise" if result.findings else "Nichts gefunden"
        if results and not result.is_complete and not totals["not-checked"]:
            todo += ", aber eine Summe nicht geprüft."
        else:
            todo += "." if result.is_complete else ", aber nicht alles geprüft."
    yield f"{summary}. {todo}"


def unseen(texts: Counter[str], reports: int, width: int) -> Iterator[str]:
    """What no check of a report sees, once for all of them."""
    yield "Was diese Prüfung nicht sieht"
    for text, number in texts.items():
        some = f" ({number} von {reports} Berichten)" if number < reports else ""
        yield textwrap.fill(
            printable(text) + some,
            width,
            initial_indent="  - ",
            subsequent_indent="    ",
            break_on_hyphens=False,
        )
    yield ""


def chosen(names: Sequence[str]) -> Iterator[tuple[str, str | None]]:
    """Every file that is meant, and what is wrong if there is none.

    A folder is the pattern *.xml in it. Windows gives patterns to the program as they are; here
    they mean the same on every system.
    """
    for name in names:
        folder, pattern = (
            (name, "*.xml") if name != "-" and os.path.isdir(name) else os.path.split(name)
        )
        if not ("*" in pattern or "?" in pattern) or os.path.isfile(name):
            yield name, None
            continue
        try:
            inside = sorted(os.listdir(folder or "."))
        except FileNotFoundError:
            yield name, "Den Ordner gibt es nicht."
            continue
        except OSError as error:
            yield name, problem(error)
            continue
        # Only * and ? are special. Hidden files are not meant, such as the ._a.xml of macOS.
        fits = re.compile(fnmatch.translate(pattern.replace("[", "[[]")), re.IGNORECASE).match
        found = [
            os.path.join(folder, file)
            for file in inside
            if fits(file) and file.startswith(".") <= pattern.startswith(".")
        ]
        # A link to nowhere is named, a folder or a pipe is not meant.
        found = [file for file in found if os.path.isfile(file) or not os.path.exists(file)]
        if not found:
            yield name, "Hier gibt es keine passende Datei."
        for file in found:
            yield file, None


def brief(result: Check) -> str:
    """One word or two for the overview of many files."""
    if not result.is_clean:
        return SEVERITIES[result.findings[0].severity]
    if not result.is_complete:
        return "nicht alles geprüft"
    return "nur Hinweise" if result.findings else "nichts gefunden"


def outcome(result: Check) -> int:
    if not result.is_clean:
        return FOUND
    return CLEAN if result.is_complete else INCOMPLETE


def arguments(argv: Sequence[str] | None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="xwasser",
        description="Prüft XWasser-Prüfberichte: Grenzwerte der TrinkwV, Aufbau und SHAPTH-Regeln.",
        epilog="Ergebnis: 0 nichts gefunden, 1 etwas gefunden, 2 nicht lesbar, "
        "3 nichts gefunden, aber nicht alles geprüft.",
    )
    parser.add_argument("--version", action="version", version=f"xwasser {__version__}")
    commands = parser.add_subparsers(required=True, metavar="BEFEHL")
    command = commands.add_parser("check", help="Prüfberichte prüfen", epilog=parser.epilog)
    command.add_argument(
        "files",
        nargs="+",
        metavar="DATEI",
        help="XML-Datei, Ordner, Muster wie *.xml, oder - für stdin",
    )
    command.add_argument("--json", action="store_true", help="Ergebnis als JSON, für Programme")
    command.add_argument(
        "--all", action="store_true", help="jeden Wert und jede Stelle einzeln zeigen"
    )
    command.add_argument(
        "--parameters",
        metavar="DATEI",
        help="Codeliste shapth-parameter (Genericode), für Pestizide",
    )
    given = sys.argv[1:] if argv is None else argv
    if given and given[0] != "check" and not given[0].startswith("-"):
        command.error(f"Den Befehl gibt es nicht. Gemeint ist: xwasser check {printable(given[0])}")
    return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        # Windows and old terminals: better a ? than no result.
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(errors="replace")
    options = arguments(argv)
    parameters = None
    if options.parameters:
        try:
            parameters = Parameters.read(options.parameters)
        except (ReadError, OSError) as error:
            print(f"{printable(options.parameters)}: {problem(error)}", file=sys.stderr)
            return UNREADABLE
    width = min(max(shutil.get_terminal_size((100, 24)).columns, 60), 120)
    codes = set()
    documents: list[dict[str, object]] = []
    overview = []
    not_seen: Counter[str] = Counter()
    reports = 0
    files = list(chosen(options.files))
    # Also for a single file, if it was found in a folder.
    named = len(files) > 1 or files[0][0] != options.files[0]
    for file, wrong in files:
        try:
            if wrong:
                raise ReadError(wrong)
            report = read(sys.stdin.buffer.read() if file == "-" else file)
        except (ReadError, OSError) as error:
            codes.add(UNREADABLE)
            documents.append({"file": file, "error": problem(error)})
            overview.append(("nicht lesbar", file))
            if not options.json:
                print(f"{printable(file)}: {problem(error)}", file=sys.stderr)
            continue
        result = check(report, parameters)
        codes.add(outcome(result))
        overview.append((brief(result), file))
        if options.json:
            documents.append({"file": file, "error": None, **result.to_dict()})
        else:
            if named:
                print(f"== {printable(file)} ==")
            shown = lines(len(report.samples), result, width, options.all)
            if named:
                not_seen.update(result.not_run)
                reports += 1
                print("\n".join(shown), end="\n\n")
            else:
                *body, last = shown
                print("\n".join([*body, *unseen(Counter(result.not_run), 1, width), last]))
    if options.json:
        # Only ASCII: it survives the code pages of Windows.
        json.dump(documents, sys.stdout, indent=2)
        print()
    elif named:
        if reports:
            print("\n".join(unseen(not_seen, reports, width)))
        print("Übersicht")
        for word, file in overview:
            print(f"  {word:<20}{printable(file)}")
    return next(code for code in (UNREADABLE, FOUND, INCOMPLETE, CLEAN) if code in codes)


def problem(error: ReadError | OSError) -> str:
    if isinstance(error, FileNotFoundError):
        return "Die Datei gibt es nicht."
    if isinstance(error, OSError):
        return f"Die Datei lässt sich nicht lesen: {error.strerror or error}"
    return str(error)


def run() -> None:
    try:
        code = main()
        # Here, and not when Python ends: there an error could not be caught any more.
        sys.stdout.flush()
        sys.exit(code)
    except BrokenPipeError:
        # The reader, such as `head`, has seen enough. What is still in the buffer goes nowhere.
        os.dup2(os.open(os.devnull, os.O_WRONLY), sys.stdout.fileno())
        sys.exit(FOUND)
    except KeyboardInterrupt:
        sys.exit(130)


if __name__ == "__main__":
    run()
