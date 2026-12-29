import datetime
import decimal
import os
import uuid
from collections.abc import Mapping, Sequence
from typing import Any, Literal, TypeAlias, TypeVar, final, overload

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

__version__: str

_T = TypeVar("_T")

_Path: TypeAlias = str | os.PathLike[str]
_Bytes: TypeAlias = bytes | bytearray | memoryview
# What can be written. A float cannot: it loses digits such as in 0.0100. What is in a record is not
# spelled out, because type checkers would then refuse most dicts with mixed values.
_Value: TypeAlias = (
    str | int | decimal.Decimal | datetime.date | uuid.UUID | Mapping[str, Any] | Sequence[Any]
)

class XWasserError(Exception):
    """Every error of this package."""

class ReadError(XWasserError):
    """The input is not a test report or not a parameter list."""

class EditError(XWasserError):
    """A change was refused; the report is as it was before."""

class WriteError(XWasserError):
    """The report cannot be written as it is."""

@final
class Report:
    """A test report (Prüfbericht) in a message 2010.

    Every element has a path with the names of the specification, counted from 1:
    `report["probe[1]/analyseergebnisParameter[4]/kommentar"]`. It starts at the test report, with a
    leading `/` at the message. `@id` at the end is an attribute.
    """

    def __new__(
        cls,
        version: Literal["1.0.0", "1.0.1"],
        *,
        product: str,
        vendor: str,
        message: Mapping[str, Any] | None = None,
        report: Mapping[str, Any] | None = None,
    ) -> Report: ...
    @property
    def version(self) -> Literal["1.0.0", "1.0.1"]: ...
    @property
    def samples(self) -> list[Sample]: ...
    def __getitem__(self, path: str, /) -> Any: ...
    @overload
    def get(self, path: str) -> Any | None: ...
    @overload
    def get(self, path: str, default: _T) -> Any | _T: ...
    def __contains__(self, path: str, /) -> bool: ...
    __iter__: None
    def __setitem__(self, path: str, new: _Value, /) -> None: ...
    def __delitem__(self, path: str, /) -> None: ...
    def add(self, path: str, value: _Value) -> str: ...
    def to_dict(self) -> dict[str, Any]: ...
    def to_bytes(self) -> bytes: ...
    def write(self, path: _Path) -> None: ...
    def __copy__(self) -> Report: ...
    def __deepcopy__(self, _memo: Any, /) -> Report: ...

@final
class Sample:
    """A sample (Probe) and its results."""

    @property
    def number(self) -> int: ...
    @property
    def path(self) -> str: ...
    @property
    def taken_at(self) -> str | None: ...
    @property
    def water(self) -> str | None: ...
    @property
    def place(self) -> str | None: ...
    @property
    def sampling_point(self) -> str | None:
        """The path of the sampling point, such as `probennahmestelle[1]`."""
    @property
    def results(self) -> tuple[Measurement, ...]: ...

@final
class Measurement:
    """One measured parameter of a sample; codes and numbers as written."""

    @property
    def path(self) -> str: ...
    @property
    def parameter(self) -> str | None: ...
    @property
    def value(self) -> str | None: ...
    @property
    def unit(self) -> str | None: ...
    @property
    def qualifier(self) -> str | None: ...
    @property
    def rating(self) -> str | None: ...
    @property
    def remark(self) -> str | None: ...
    def __eq__(self, other: object, /) -> bool: ...

@final
class Judgement:
    """The verdict on one result."""

    @property
    def path(self) -> str: ...
    @property
    def sample(self) -> int: ...
    @property
    def taken_at(self) -> str | None: ...
    @property
    def parameter(self) -> str | None: ...
    @property
    def name(self) -> str | None: ...
    @property
    def value(self) -> str | None:
        """The number as written; what it means is in `qualifier`."""
    @property
    def qualifier(self) -> str | None: ...
    @property
    def unit(self) -> str | None: ...
    @property
    def measured(self) -> str | None:
        """Number, sign and unit in German form: `< 0,010 mg/l`."""
    @property
    def verdict(
        self,
    ) -> Literal["within", "exceeded", "by-laboratory", "no-limit", "not-checked"]: ...
    @property
    def limit(self) -> str | None: ...
    @property
    def source(self) -> str | None: ...
    @property
    def reason(self) -> str | None: ...
    def __eq__(self, other: object, /) -> bool: ...

@final
class Finding:
    """Something to act on; `str(finding)` is the sentence with its source."""

    @property
    def code(self) -> str: ...
    @property
    def severity(self) -> Literal["duty", "reject", "may-reject", "note"]: ...
    @property
    def path(self) -> str: ...
    @property
    def line(self) -> int | None: ...
    @property
    def source(self) -> str: ...
    @property
    def text(self) -> str: ...
    def __eq__(self, other: object, /) -> bool: ...

@final
class Check:
    """The outcome of `check`."""

    @property
    def results(self) -> tuple[Judgement, ...]:
        """One entry for each result, none left out."""
    @property
    def findings(self) -> tuple[Finding, ...]:
        """What to act on, the most urgent first."""
    @property
    def not_run(self) -> tuple[str, ...]:
        """Checks that did not run or cannot, each said once."""
    @property
    def is_clean(self) -> bool:
        """No finding but notes. Not checked is not clean: see `is_complete`."""
    @property
    def is_complete(self) -> bool:
        """Every result was judged, and the sums with a limit too."""
    def to_json(self) -> str: ...
    def to_dict(self) -> dict[str, Any]: ...

@final
class Parameter:
    """One parameter of the official list."""

    @property
    def code(self) -> str: ...
    @property
    def name(self) -> str: ...
    @property
    def unit(self) -> str: ...
    @property
    def teis(self) -> str: ...
    @property
    def octoware(self) -> str: ...

@final
class Parameters:
    """The official parameter list (`shapth-parameter`), read from a genericode file."""

    @staticmethod
    def read(source: _Path | _Bytes) -> Parameters: ...
    @overload
    def find(self, *, teis: str, octoware: None = None) -> list[Parameter]: ...
    @overload
    def find(self, *, teis: None = None, octoware: str) -> list[Parameter]: ...
    def __getitem__(self, code: str, /) -> Parameter: ...
    def __contains__(self, code: str, /) -> bool: ...
    def __len__(self) -> int: ...

def read(source: _Path | _Bytes) -> Report: ...
def check(report: Report, parameters: Parameters | None = None) -> Check: ...
