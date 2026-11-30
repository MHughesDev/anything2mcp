// GENERATED: do not edit. Written by scripts/generate-actions.js from the OpenAPI
// document the engine serves at /api/v1/openapi.json (engine version 0.1.0),
// for the actions bindings/surface.json lists and no other. A test fails when this
// file differs from what the generator writes. To change a method, change the
// action in the engine, save the new document, and run the generator; to add one,
// add its action to the surface. Every other action is reached with `call`.

import type { CallOptions, Response } from "./index";

/**
 * The input of `run.cancel`.
 */
export interface RunCancelInput {
  run_id: string;
}

/**
 * The input of `run.get`.
 */
export interface RunGetInput {
  run_id: string;
}

/**
 * The input of `run.resume`.
 */
export interface RunResumeInput {
  run_id: string;
  wait_seconds?: number;
}

/**
 * The input of `tool.call`.
 */
export interface ToolCallInput {
  tool: string;
  environment?: string;
  input?: Record<string, unknown>;
  source_file?: string;
  source_rows?: Record<string, unknown>[];
  wait_seconds?: number;
}

/**
 * The input of `tool.search`.
 */
export interface ToolSearchInput {
  full?: boolean;
  kind?: "operation" | "pipeline";
  limit?: number;
  module?: string;
  offset?: number;
  query?: string;
  target?: string;
}

/** Every action this module has a method for, in the order of the document. */
export declare const ACTIONS: readonly string[];

/** The typed methods. `Client` extends this class. */
export declare abstract class Actions {
  /** Sends one action by its name, such as `engine.status`, with its input. */
  abstract call(action: string, input?: Record<string, unknown>, options?: CallOptions): Promise<Response>;

  /**
   * Stop a running or waiting run. Says what was completed before it stopped. The
   * engine action is `run.cancel`.
   */
  runCancel(input: RunCancelInput, options?: CallOptions): Promise<Response>;

  /**
   * The status, progress, result, and trace reference of one run. The engine action is
   * `run.get`.
   */
  runGet(input: RunGetInput, options?: CallOptions): Promise<Response>;

  /**
   * Continue a run that rests or stopped. The engine reconciles every doubtful record
   * first; an approved write goes on from its checkpoint. The engine action is
   * `run.resume`.
   */
  runResume(input: RunResumeInput, options?: CallOptions): Promise<Response>;

  /**
   * Call one published operation or pipeline by name with its input. Returns the result
   * of a read, or the run's resting state (such as needs_approval) with the next step.
   * A write never proceeds without a person's approval. The engine action is
   * `tool.call`.
   */
  toolCall(input: ToolCallInput, options?: CallOptions): Promise<Response>;

  /**
   * Find operations and pipelines of the published targets by words or module. Returns
   * names, one-line descriptions, effects, and whether each can be called now; call
   * tool.describe for a schema. The engine action is `tool.search`.
   */
  toolSearch(input?: ToolSearchInput, options?: CallOptions): Promise<Response>;
}
