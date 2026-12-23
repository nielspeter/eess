"""What eess-py raises (plan 0686, task 56), as eess-ts throws it: a rule that failed raises an
`AssertionError` (`ArchRuleError`), so a failing rule reads as a failed pytest test, its message the
kernel's report; a rule eess cannot judge as written, or a project it cannot read, is refused by name
(`ArchConfigError`, its `reason` the name), never a verdict; the engine's own fault is neither
(`EngineFault`). Standard library only."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from typing import Any

__all__ = ["ArchConfigError", "ArchRuleError", "EngineFault", "Finding", "Receipt", "Refused"]


def _again(kind: type[BaseException], args: tuple[Any, ...], held: Mapping[str, Any]) -> BaseException:
    made = kind.__new__(kind, *args)
    made.__dict__.update(held)
    return made


class _Sent:
    """An exception that comes out of a worker process as it was raised there. Python makes one again by calling its class
    with its message alone, which is an error of its own where the class takes more: `multiprocessing.Pool` then never
    answers its caller, and `concurrent.futures` says the pool broke. So it is made without its `__init__`, from its
    message and what it holds."""

    args: tuple[Any, ...]

    def __reduce__(self) -> tuple[Any, ...]:
        return _again, (type(self), self.args, dict(self.__dict__))


class ArchConfigError(_Sent, Exception):
    """A rule eess cannot judge as written, or a project it cannot read: refused by name, never a
    verdict. `reason` is the refusal's name (ADR-025 clause 5's list for the engine's, `roots-not-read`
    and `environment-not-read` for what eess-py reads before it asks), `subject` what is refused."""

    reason: str = "config"

    def __init__(self, message: str, *, reason: str | None = None, subject: str | None = None) -> None:
        super().__init__(message)
        if reason is not None:
            self.reason = reason
        self.subject = subject


def refusing(excinfo: Any) -> bool:
    """A module's `__tracebackhide__`, which pytest asks of what was raised: its frames are left out of what pytest prints of a
    refusal, which says itself what to write, and are printed of every other error, for that is eess's own fault."""
    return bool(excinfo.errisinstance(ArchConfigError))


class Refused(ArchConfigError):
    """A rule the engine refused, by the name of its reason (`reason`) and with what it says (`detail`):
    no other engine answers in its place (ADR-025 clause 5)."""

    def __init__(self, subject: str, reason: str, detail: str) -> None:
        super().__init__(
            f'eess-native declined rule "{subject}" ({reason}): {detail}\nNo other engine answers in its place.',
            reason=reason,
            subject=subject,
        )
        self.detail = detail


class EngineFault(_Sent, RuntimeError):
    """The engine faulted while it judged a rule (a panic it caught): a fault of the engine's, never a
    refusal and never a verdict (ADR-025 clause 15)."""

    def __init__(self, fault: str, detail: str, at: str | None = None) -> None:
        where = f" at {at}" if at else ""
        super().__init__(f"eess-native faulted ({fault}){where}: {detail}")
        self.fault = fault
        self.detail = detail
        self.at = at


@dataclass(frozen=True)
class Finding:
    """One finding, as the kernel wrote it: what is wrong (`message`) with which element of which file
    and line, under which rule, why the rule holds (`because`) and what to do (`suggestion`). `file` is
    the file's absolute path, as eess-ts's findings name theirs; the report writes it from the working
    directory. `data` is the finding whole, every key the kernel wrote."""

    rule: str
    element: str
    file: str
    line: int
    message: str
    rule_id: str | None = None
    because: str | None = None
    suggestion: str | None = None
    docs: str | None = None
    severity: str | None = None
    data: Mapping[str, Any] = field(default_factory=dict, compare=False, repr=False)

    @classmethod
    def of(cls, said: Mapping[str, Any]) -> Finding:
        def text(key: str) -> str | None:
            value = said.get(key)
            return value if isinstance(value, str) else None

        return cls(
            rule=str(said.get("rule", "")),
            element=str(said.get("element", "")),
            file=str(said.get("file", "")),
            line=int(said.get("line", 0)),
            message=str(said.get("message", "")),
            rule_id=text("ruleId"),
            because=text("because"),
            suggestion=text("suggestion"),
            docs=text("docs"),
            severity=text("severity"),
            data=dict(said),
        )


class Receipt(list[Finding]):
    """What `.violations()` returns, as eess-ts's does: the findings the filters left, and the evidence
    beside them (ADR-010, ADR-014): how many subjects the rule examined (`examined`), and the rest of
    what the kernel says of them (`evidence`); what the walk did not walk (`left_out`) and what the
    caller declared of its tests' runs (`declared`)."""

    def __init__(
        self,
        findings: Sequence[Finding],
        evidence: Mapping[str, Any] | None,
        left_out: Sequence[Mapping[str, Any]] = (),
        declared: Mapping[str, Any] | None = None,
    ) -> None:
        super().__init__(findings)
        self.evidence: dict[str, Any] = dict(evidence or {})
        self.examined: int = int(self.evidence.get("examined", 0))
        self.left_out: list[dict[str, Any]] = [dict(entry) for entry in left_out]
        self.declared: dict[str, Any] | None = dict(declared) if declared is not None else None


class ArchRuleError(_Sent, AssertionError):
    """A rule failed: its message is the kernel's report, so a failing rule reads as a failed pytest
    test. `violations` are the findings that failed it, `reason` the reason the kernel gave."""

    def __init__(self, report: str, violations: Sequence[Finding], reason: str | None = None) -> None:
        super().__init__(report)
        self.violations: list[Finding] = list(violations)
        self.reason = reason
