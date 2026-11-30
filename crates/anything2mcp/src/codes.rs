//! The failure codes this crate adds: what the product itself refuses,
//! before the kernel is asked.

a2m_core::failure_codes! {
    PACK_NOT_BUILT = Input, "pack_not_built",
        meaning "A setting names a first-party pack this build was made without: the build feature that compiles the pack in was off (decision 0509). A target that names a surface kind of such a pack is refused by the compiler as `kernel.pack_not_built`.",
        next "Use the full build of Anything2MCP, which has every pack, or a build with the pack's feature; or take the pack's name out of the setting.";
    DOOR_DISABLED = Policy, "door_disabled",
        meaning "The door a request came through, or the stdio proxy that would carry it, is switched off by the setting `doors.enabled` (decision 0509): `mcp` serves the stdio proxy and the MCP endpoints, `rest` the REST routes for a program that is not this one's command line, which is never off.",
        next "Add the door to the setting `doors.enabled`, or remove that setting so that every door is on, then start the engine again.";
    TOOLSET_DISABLED = Policy, "toolset_disabled",
        meaning "A client asked for a built-in toolset the setting `toolsets.enabled` switched off (decision 0509).",
        next "Ask for a toolset that is on, or add this one to the setting `toolsets.enabled`, then start the engine again.";
}
