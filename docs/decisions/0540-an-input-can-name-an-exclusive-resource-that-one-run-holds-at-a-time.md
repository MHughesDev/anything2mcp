# 0540. An input can name an exclusive resource, which one run holds at a time

**Status:** Accepted. A design decision any agent may supersede with evidence. The owner had not read this record when it was merged.

**Date:** 2026-12-09

**Changes:** the inputs of an operation and of a pipeline in the target files (`exclusive`), the compiled input (`CompiledInput::exclusive`, left out of the encoding when absent, so every compiled target compiled before keeps its digest) and `CompiledTarget::exclusive_inputs` in `a2m-core`; the lint code `kernel.exclusive_invalid` and the pipeline's carrying rule in `a2m-files`; `ResourceKey::of_input` and one fix to the dispatch order in `a2m-sched`; the submitters of every run kind in `a2m-actions` (a tool's run, its resume, a try, a watch's check, a canary). [Section 205](../spec/2-kernel/205-target-files.md) and the [file formats](../reference/file-formats.md); the crate designs of [a2m-sched](../architecture/crates/a2m-sched.md) and [a2m-files](../architecture/crates/a2m-files.md). No new failure code.

## Context

The owner's direction is the one [decision 0533](0533-the-mcp-pack-reads-an-answer-sent-as-an-event-stream-up-to-its-response.md) records, in its words: a local MCP service that serves a person's devices or programs keeps no automation suite of its own, and the gaps of issue 49 that made it keep one are closed one at a time. Item 8 of the issue is this record's.

A local service that serves devices runs one automation on one device at a time: two runs that both tap the same phone's screen undo each other. Which device a run uses is an argument of the operation, such as `device_id`, so it is known only when the run is called. The scheduler already serializes jobs on exclusive keys (`JobRequirements::exclusive`, the table `resource_holds`, at most one leased job per key, a waiting job keeping its place, a limit on the wait), and already names what a mode's write pauses alone by `ResourceKey::held_alone` ([decision 0148](0148-the-provider-contract-and-the-scheduler-after-their-safety-audit.md)). What was missing is a way for a target to say that a value of an input names such a thing.

**Alternatives weighed.**

- *The input declares it in the target files, `exclusive: <resource>`* (chosen). It is the kernel's, so every pack's operations can use it, and the compiled target carries it, so a reviewer and the digest see it. The submitter knows the input's value when it submits, which is when the key has to be known.
- *The MCP pack's mapping declares it.* The mapping is that pack's own file, and the key would still have to be made by the submitter in `a2m-actions`, which does not read a pack's mapping. A mapping lowers to operations; it can set this field on the operation it writes.
- *A second run on a held device is refused at once as `busy`.* Rejected as the default: an agent that queues two automations for one phone wants them run in turn. It waits instead, in order, up to the queue limit every job has (five minutes by default), and only then stops as `busy`/`resource_in_use`, the code a wait for an exclusive resource already ends with.
- *A run keeps its device while it rests for a person.* Rejected: a run waiting for an approval would hold a phone for as long as nobody answers, and the device can change under it anyway while it waits, which the write's checks already meet. A rest frees the device; the resume takes it again in turn.
- *Only writes hold it.* Rejected: a read of a phone's screen while another run types on it reads a screen half way through. Every run kind holds it, reads and tries and a watch's or canary's check included.

## Decision

1. **The declaration.** An input of an operation or a pipeline may carry `exclusive: <resource>`, a word of at most 32 characters (`device`, `printer`). Its value then names one thing of that kind. The input is required or has a default, so no call leaves it out, and its type is text, a choice, or a whole number. A pipeline gives such an input to a step only as its own input marked with the same resource, written whole as `input.<name>`, so that the pipeline's run holds what each step uses; leaving it out of the step is refused too. Each departure is `kernel.exclusive_invalid`, an error.
2. **The key.** `ResourceKey::of_input` names the thing by the workspace, the target, the environment, the resource, and the value after its field type has normalized it, hashed (`resource:<workspace>/<resource>/<digest>`). `" A-100 "` and `A-100` of a type that trims are one device; one device in two environments, or under two targets, are two keys.
3. **Who holds it.** Every job of a run carries the run's keys, and each is taken in the transaction that leases the job, so one run at a time holds a device. A second run on it waits in order behind it, does not reach its driver, and stops as `busy`/`resource_in_use` when its queue limit passes. A run on another device goes ahead.
4. **Release.** The end of a job frees what it holds: a run that completes, fails, is refused, is cancelled, or stops with nothing in doubt frees the device at once. A run that stops in doubt passes it to its reconcile, which holds it until it ends, so nothing else touches the device until the record is known. A lost lease, and a runner whose process ended (an engine that stopped half way), quarantine the job and pass its keys to the reconcile the same way, across a restart of the engine, since the holds are in the store. A rest frees it, and the resume takes it again in turn from the run's stored input.
5. **A fix to the order.** A reconcile that inherits a key could wait behind a job that waited for that key, while that job waited for the reconcile: neither was handed out. A key a job holds already is now its own, whoever waits for it.

## Consequences

- A local MCP service that serves devices marks its device argument and needs no queue of its own; two agents asking for one phone get it in turn.
- A watch's or canary's check that finds the device held waits for it like a run, and is put off for a minute if it cannot be submitted.
- **Residual: two targets over one upstream are not kept apart.** The key names the target, so two targets that reach the same service share no key. A shared name across targets would need a resource the engine's settings name; recorded, not closed.
- Proven by `crates/a2m-sched/tests/resource.rs` with fault injection at each way a run ends (completed, stopped with nothing in doubt, stopped in doubt and its reconcile, rested and resumed, a lost lease through the quarantine and the reconcile, a runner whose process ended across a restart of the store); by `exclusive.rs` of `a2m-actions` through a tool call (a second call on the same device, written with spaces, waits and does not reach the driver while a call on another device completes, then takes its turn); by the compiler's cases in `crates/a2m-files/src/tests/example.rs`; and by `a2m-core`'s test that an absent mark leaves the bytes alone.

## Would reopen it

Two targets wrapping one service that need one device kept apart; a device that has to stay held across a rest; or a resource that needs more than one value to name it.
