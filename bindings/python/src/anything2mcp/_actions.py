"""Typed methods, one per action of the engine. GENERATED: do not edit.

Written by ``tools/generate_actions.py`` from ``tools/openapi.json``, the
OpenAPI document the engine serves at ``/api/v1/openapi.json`` (engine
version 0.1.0), for the actions ``bindings/surface.json`` lists and no
other. A test fails when this file differs from what the generator writes.
To change a method, change the action in the engine, save the new document,
and run the generator; to add one, add its action to the surface.

Each method names its action and passes its input. It returns the engine's
:class:`Response` as :meth:`Client.call` does, and branches on nothing.
Every other action is reached with :meth:`Client.call`.
"""

from __future__ import annotations

from typing import TYPE_CHECKING, Any, Dict, List, Literal, Mapping, Optional, Union

if TYPE_CHECKING:
    from ._client import Response

__all__ = ["Actions", "ACTIONS"]

#: Every action this module has a method for, in the order of the document.
ACTIONS = (
    "run.cancel",
    "run.get",
    "run.resume",
    "tool.call",
    "tool.search",
)


class Actions:
    """The typed methods. :class:`Client` inherits them."""

    def call(
        self,
        action: str,
        input: Optional[Mapping[str, Any]] = None,
        *,
        idempotency_key: Optional[str] = None,
    ) -> "Response":  # pragma: no cover - the client supplies it
        raise NotImplementedError

    def _action(
        self, action: str, fields: Dict[str, Any], idempotency_key: Optional[str]
    ) -> "Response":
        # An input left out is left out of the request; nothing else is decided here.
        given = {key: value for key, value in fields.items() if value is not None}
        return self.call(action, given, idempotency_key=idempotency_key)

    def run_cancel(
        self,
        *,
        run_id: str,
        idempotency_key: Optional[str] = None,
    ) -> "Response":
        """Stop a running or waiting run. Says what was completed before it
        stopped.

        The engine action is ``run.cancel``.
        """
        return self._action("run.cancel", {"run_id": run_id}, idempotency_key)

    def run_get(
        self,
        *,
        run_id: str,
        idempotency_key: Optional[str] = None,
    ) -> "Response":
        """The status, progress, result, and trace reference of one run.

        The engine action is ``run.get``.
        """
        return self._action("run.get", {"run_id": run_id}, idempotency_key)

    def run_resume(
        self,
        *,
        run_id: str,
        wait_seconds: Optional[int] = None,
        idempotency_key: Optional[str] = None,
    ) -> "Response":
        """Continue a run that rests or stopped. The engine reconciles every
        doubtful record first; an approved write goes on from its checkpoint.

        The engine action is ``run.resume``.
        """
        return self._action(
            "run.resume",
            {
                "run_id": run_id,
                "wait_seconds": wait_seconds,
            },
            idempotency_key,
        )

    def tool_call(
        self,
        *,
        tool: str,
        environment: Optional[str] = None,
        input: Optional[Dict[str, Any]] = None,
        source_file: Optional[str] = None,
        source_rows: Optional[List[Dict[str, Any]]] = None,
        wait_seconds: Optional[int] = None,
        idempotency_key: Optional[str] = None,
    ) -> "Response":
        """Call one published operation or pipeline by name with its input. Returns
        the result of a read, or the run's resting state (such as
        needs_approval) with the next step. A write never proceeds without a
        person's approval.

        The engine action is ``tool.call``.
        """
        return self._action(
            "tool.call",
            {
                "tool": tool,
                "environment": environment,
                "input": input,
                "source_file": source_file,
                "source_rows": source_rows,
                "wait_seconds": wait_seconds,
            },
            idempotency_key,
        )

    def tool_search(
        self,
        *,
        full: Optional[bool] = None,
        kind: Optional[Literal["operation", "pipeline"]] = None,
        limit: Optional[int] = None,
        module: Optional[str] = None,
        offset: Optional[int] = None,
        query: Optional[str] = None,
        target: Optional[str] = None,
        idempotency_key: Optional[str] = None,
    ) -> "Response":
        """Find operations and pipelines of the published targets by words or
        module. Returns names, one-line descriptions, effects, and whether each
        can be called now; call tool.describe for a schema.

        The engine action is ``tool.search``.
        """
        return self._action(
            "tool.search",
            {
                "full": full,
                "kind": kind,
                "limit": limit,
                "module": module,
                "offset": offset,
                "query": query,
                "target": target,
            },
            idempotency_key,
        )
