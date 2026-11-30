"""Tests of the generated methods.

The first test is the one that stops drift: the committed module must be
exactly what the generator writes from the saved OpenAPI document. The
others hold the shape of a method: it names its action, passes its input,
leaves out what was not given, and decides nothing.

Run: ``python -m unittest discover -s tests`` from ``bindings/python``.
"""

from __future__ import annotations

import importlib.util
import inspect
import json
import sys
import unittest
from pathlib import Path
from typing import Any, Dict, Optional

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "src"))

from anything2mcp import Client, _actions  # noqa: E402

_spec = importlib.util.spec_from_file_location("generate_actions", ROOT / "tools" / "generate_actions.py")
assert _spec is not None and _spec.loader is not None
generator = importlib.util.module_from_spec(_spec)
sys.modules["generate_actions"] = generator
_spec.loader.exec_module(generator)

DOCUMENT = json.loads((ROOT / "tools" / "openapi.json").read_text(encoding="utf-8"))
SURFACE_FILE = ROOT.parent / "surface.json"
SURFACE = generator.surface_of(SURFACE_FILE.read_text(encoding="utf-8"))
#: The trimmed surface decision 0508 names: search, call, get a run, resume
#: it, cancel it.
TRIMMED = ["tool.search", "tool.call", "run.get", "run.resume", "run.cancel"]


class Recorder(_actions.Actions):
    """Stands in for a client: records what a method sent to ``call``."""

    def call(self, action: str, input: Optional[Dict[str, Any]] = None, *, idempotency_key: Optional[str] = None) -> Any:  # type: ignore[override]
        self.sent = (action, input, idempotency_key)
        return "answer"


class GeneratedModuleTests(unittest.TestCase):
    def test_the_committed_module_is_what_the_generator_writes(self) -> None:
        written = generator.render(DOCUMENT, SURFACE)
        committed = (ROOT / "src" / "anything2mcp" / "_actions.py").read_text(encoding="utf-8")
        self.assertEqual(
            committed,
            written,
            "run `python3 tools/generate_actions.py` from bindings/python and commit the result",
        )

    def test_the_client_has_a_method_for_each_action_of_the_surface_and_no_other(self) -> None:
        # Decision 0508, point 6: the list is an input to the generator, so
        # a regeneration cannot add the rest.
        self.assertEqual(SURFACE, TRIMMED)
        self.assertEqual(sorted(_actions.ACTIONS), sorted(TRIMMED))
        for action in TRIMMED:
            self.assertTrue(callable(getattr(Client, action.replace(".", "_"))), action)
        every = [name for name, _ in generator.actions_of(DOCUMENT)]
        self.assertGreater(len(every), 80)
        for action in every:
            if action not in TRIMMED:
                self.assertFalse(hasattr(Client, action.replace(".", "_")), action)
        # The generic call stays.
        self.assertTrue(callable(Client.call))

    def test_check_fails_when_the_surface_and_the_module_differ(self) -> None:
        import tempfile

        with tempfile.TemporaryDirectory() as scratch:
            fewer = Path(scratch) / "surface.json"
            fewer.write_text(json.dumps({"actions": TRIMMED[:4]}), encoding="utf-8")
            committed = ROOT / "src" / "anything2mcp" / "_actions.py"
            self.assertEqual(generator.main(["--check", "--surface", str(SURFACE_FILE)]), 0)
            self.assertEqual(generator.main(["--check", "--surface", str(fewer), "--out", str(committed)]), 1)

    def test_a_surface_it_cannot_follow_stops_the_generator(self) -> None:
        for text in ("{}", '{"actions": []}', '{"actions": ["tool"]}', '{"actions": ["tool.call", "tool.call"]}', "[]"):
            with self.assertRaises(generator.GenerateError, msg=text):
                generator.surface_of(text)
        # An action the document gives no method is not left out quietly.
        unbuilt = next(
            item["post"]["x-action"]
            for item in DOCUMENT["paths"].values()
            if "post" in item and item["post"].get("x-sdk") is False
        )
        with self.assertRaises(generator.GenerateError):
            generator.render(DOCUMENT, TRIMMED + [unbuilt])
        with self.assertRaises(generator.GenerateError):
            generator.render(DOCUMENT, TRIMMED + ["no_such.action"])

    def test_an_action_with_no_handler_has_no_method(self) -> None:
        # Decision 0437, point 5. Which actions are built is read where
        # `tools/contracts.py` reads it, from `handler_for` in `a2m-actions`;
        # the saved document must say `x-sdk: true` for exactly those, and
        # the client has a method for nothing else.
        repository = ROOT.parent.parent
        sys.path.insert(0, str(repository / "tools"))
        try:
            import contracts
        finally:
            sys.path.remove(str(repository / "tools"))
        built = contracts.built_actions(repository)
        described = set()
        for item in DOCUMENT["paths"].values():
            for operation in item.values():
                action = operation.get("x-action")
                if action:
                    described.add(action)
                    self.assertIs(operation["x-sdk"], action in built, action)
        unbuilt = described - built
        for action in unbuilt:
            self.assertNotIn(action, _actions.ACTIONS)
            self.assertFalse(hasattr(Client, action.replace(".", "_")), action)
        self.assertTrue(set(_actions.ACTIONS) <= described & built)

    def test_the_generated_methods_are_keyword_only(self) -> None:
        for action in _actions.ACTIONS:
            method = getattr(Client, action.replace(".", "_"))
            for name, parameter in list(inspect.signature(method).parameters.items())[1:]:
                self.assertEqual(parameter.kind, inspect.Parameter.KEYWORD_ONLY, f"{action}.{name}")


class MethodShapeTests(unittest.TestCase):
    def test_a_method_names_its_action_and_passes_only_what_was_given(self) -> None:
        recorder = Recorder()
        answer = recorder.tool_call(tool="example_order_get", input={"order_id": "A-100"})
        self.assertEqual(answer, "answer")
        self.assertEqual(
            recorder.sent,
            ("tool.call", {"tool": "example_order_get", "input": {"order_id": "A-100"}}, None),
        )

    def test_an_idempotency_key_goes_with_the_call(self) -> None:
        recorder = Recorder()
        recorder.tool_call(tool="example_order_get", idempotency_key="example-key-1")
        self.assertEqual(recorder.sent[2], "example-key-1")

    def test_noun_and_verb_are_joined_as_the_action_names_them(self) -> None:
        recorder = Recorder()
        recorder.run_get(run_id="r1")
        self.assertEqual(recorder.sent[0], "run.get")
        recorder.tool_search()
        self.assertEqual(recorder.sent, ("tool.search", {}, None))

    def test_a_required_input_cannot_be_left_out(self) -> None:
        with self.assertRaises(TypeError):
            Recorder().tool_call()  # type: ignore[call-arg]

    def test_a_reserved_word_gets_a_trailing_underscore_and_is_sent_by_its_own_name(self) -> None:
        # The document's built actions have no field named `from` today, so
        # the method is generated from a document that has one.
        schema = {
            "type": "object",
            "additionalProperties": False,
            "required": ["from", "to"],
            "properties": {"from": {"type": "string"}, "to": {"type": "string"}},
        }
        document = {
            "info": {"version": "9.9.9"},
            "paths": {
                "/api/v1/actions/thing.compare": {
                    "post": {
                        "x-action": "thing.compare",
                        "x-sdk": True,
                        "summary": "Compares two things.",
                        "requestBody": {"content": {"application/json": {"schema": schema}}},
                    }
                }
            },
        }
        namespace: Dict[str, Any] = {"__name__": "generated_actions"}
        exec(compile(generator.render(document), "generated_actions", "exec"), namespace)

        class Recorded(namespace["Actions"]):  # type: ignore[misc, valid-type]
            def call(self, action: str, input: Optional[Dict[str, Any]] = None, *, idempotency_key: Optional[str] = None) -> Any:
                self.sent = (action, input, idempotency_key)
                return "answer"

        recorder = Recorded()
        recorder.thing_compare(from_="a", to="b")
        self.assertEqual(recorder.sent, ("thing.compare", {"from": "a", "to": "b"}, None))
        with self.assertRaises(TypeError):
            recorder.thing_compare(**{"from": "a", "to": "b"})


class MethodNameTests(unittest.TestCase):
    """The rule both generators apply (decision 0405)."""

    def test_an_underscore_in_a_noun_or_a_verb_stays_and_the_dot_becomes_one(self) -> None:
        self.assertEqual(generator.method_name("tool.call"), "tool_call")
        self.assertEqual(generator.method_name("policy.tools_allowed"), "policy_tools_allowed")
        self.assertEqual(generator.method_name("spec.import"), "spec_import")

    def test_a_name_of_another_form_stops_the_generator(self) -> None:
        for action in ("tool", "a.b.c", "Tool.call", "tool.Call", "a._b", "a.b_", "a.b__c", "a-b.c", "1a.b", ""):
            with self.assertRaises(generator.GenerateError, msg=action):
                generator.method_name(action)


class GeneratorTests(unittest.TestCase):
    def document(self, schema: Dict[str, Any], summary: str = "Does a thing.") -> Dict[str, Any]:
        return {
            "info": {"version": "9.9.9"},
            "paths": {
                "/api/v1/actions/thing.do": {
                    "post": {
                        "x-action": "thing.do",
                        "x-sdk": True,
                        "summary": summary,
                        "requestBody": {"content": {"application/json": {"schema": schema}}},
                    }
                }
            },
        }

    def test_an_input_field_named_like_the_per_call_keyword_is_not_generated_twice(self) -> None:
        text = generator.render(
            self.document(
                {
                    "type": "object",
                    "additionalProperties": False,
                    "required": ["idempotency_key", "name"],
                    "properties": {"idempotency_key": {"type": "string"}, "name": {"type": "string"}},
                }
            )
        )
        method = text[text.index("    def thing_do("):]
        self.assertEqual(method.count("idempotency_key: Optional[str] = None"), 1)
        self.assertNotIn("idempotency_key: str", text)
        self.assertNotIn('"idempotency_key":', text)
        compile(text, "_actions.py", "exec")

    def test_types_come_from_the_schema(self) -> None:
        text = generator.render(
            self.document(
                {
                    "type": "object",
                    "additionalProperties": False,
                    "required": ["mode"],
                    "properties": {
                        "mode": {"enum": ["a", "b"], "type": "string"},
                        "count": {"type": "integer", "description": "How many."},
                        "ratio": {"type": "number"},
                        "flag": {"type": "boolean"},
                        "names": {"type": "array", "items": {"type": "string"}},
                        "extra": {"type": "object"},
                        "any": {},
                    },
                }
            )
        )
        for expected in (
            'mode: Literal["a", "b"],',
            "count: Optional[int] = None,",
            "ratio: Optional[float] = None,",
            "flag: Optional[bool] = None,",
            "names: Optional[List[str]] = None,",
            "extra: Optional[Dict[str, Any]] = None,",
            "any: Optional[Any] = None,",
            "count: How many.",
        ):
            self.assertIn(expected, text)
        compile(text, "<generated>", "exec")

    def test_an_action_without_an_sdk_face_gets_no_method(self) -> None:
        schema = {"type": "object", "additionalProperties": False, "properties": {}}
        document = self.document(schema)
        document["paths"]["/api/v1/actions/thing.skip"] = {
            "post": {**document["paths"]["/api/v1/actions/thing.do"]["post"], "x-action": "thing.skip", "x-sdk": False}
        }
        text = generator.render(document)
        self.assertIn("def thing_do(", text)
        self.assertNotIn("thing_skip", text)
        self.assertNotIn("thing.skip", text)

    def test_a_route_that_does_not_say_whether_it_has_a_method_stops_the_generator(self) -> None:
        schema = {"type": "object", "additionalProperties": False, "properties": {}}
        for value in (None, "true", 1):
            document = self.document(schema)
            operation = document["paths"]["/api/v1/actions/thing.do"]["post"]
            if value is None:
                del operation["x-sdk"]
            else:
                operation["x-sdk"] = value
            with self.assertRaises(generator.GenerateError, msg=repr(value)):
                generator.render(document)

    def test_a_document_it_does_not_understand_stops_the_generator(self) -> None:
        free = {"type": "object", "additionalProperties": {}, "properties": {}}
        with self.assertRaises(generator.GenerateError):
            generator.render(self.document(free))
        with self.assertRaises(generator.GenerateError):
            generator.render(self.document({"type": "object", "additionalProperties": False}, summary=""))
        with self.assertRaises(generator.GenerateError):
            generator.render({"info": {}, "paths": {}})


if __name__ == "__main__":
    unittest.main()
