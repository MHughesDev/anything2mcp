// GENERATED: do not edit. Written by scripts/generate-actions.js from the OpenAPI
// document the engine serves at /api/v1/openapi.json (engine version 0.1.0),
// for the actions bindings/surface.json lists and no other. A test fails when this
// file differs from what the generator writes. To change a method, change the
// action in the engine, save the new document, and run the generator; to add one,
// add its action to the surface. Every other action is reached with `call`.

"use strict";

// Every action this module has a method for, in the order of the document.
const ACTIONS = Object.freeze([
  "run.cancel",
  "run.get",
  "run.resume",
  "tool.call",
  "tool.search",
]);

// Each method names its action and passes its input to `call`, which the client
// supplies. It resolves to the engine's response and branches on nothing.
class Actions {
  /**
   * Stop a running or waiting run. Says what was completed before it stopped. The
   * engine action is `run.cancel`.
   */
  runCancel(input, options = {}) {
    return this.call("run.cancel", input, options);
  }

  /**
   * The status, progress, result, and trace reference of one run. The engine action is
   * `run.get`.
   */
  runGet(input, options = {}) {
    return this.call("run.get", input, options);
  }

  /**
   * Continue a run that rests or stopped. The engine reconciles every doubtful record
   * first; an approved write goes on from its checkpoint. The engine action is
   * `run.resume`.
   */
  runResume(input, options = {}) {
    return this.call("run.resume", input, options);
  }

  /**
   * Call one published operation or pipeline by name with its input. Returns the result
   * of a read, or the run's resting state (such as needs_approval) with the next step.
   * A write never proceeds without a person's approval. The engine action is
   * `tool.call`.
   */
  toolCall(input, options = {}) {
    return this.call("tool.call", input, options);
  }

  /**
   * Find operations and pipelines of the published targets by words or module. Returns
   * names, one-line descriptions, effects, and whether each can be called now; call
   * tool.describe for a schema. The engine action is `tool.search`.
   */
  toolSearch(input = {}, options = {}) {
    return this.call("tool.search", input, options);
  }
}

module.exports = { ACTIONS, Actions };
