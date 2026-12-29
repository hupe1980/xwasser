"""XWasser, the German standard for drinking-water test reports: read, checked and written.

>>> import xwasser
>>> report = xwasser.read("bericht.xml")              # doctest: +SKIP
>>> for finding in xwasser.check(report).findings:    # doctest: +SKIP
...     print(finding)
"""

from ._native import (
    Check,
    EditError,
    Finding,
    Judgement,
    Measurement,
    Parameter,
    Parameters,
    ReadError,
    Report,
    Sample,
    WriteError,
    XWasserError,
    __version__,
    check,
    read,
)

__all__ = [
    "Check",
    "EditError",
    "Finding",
    "Judgement",
    "Measurement",
    "Parameter",
    "Parameters",
    "ReadError",
    "Report",
    "Sample",
    "WriteError",
    "XWasserError",
    "__version__",
    "check",
    "read",
]
