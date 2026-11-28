//! The failure codes this crate adds: what the product itself refuses,
//! before the kernel is asked.

a2m_core::failure_codes! {
    PACK_NOT_BUILT = Input, "pack_not_built",
        meaning "A setting names a first-party pack this build was made without: the build feature that compiles the pack in was off (decision 0509). A target that names a surface kind of such a pack is refused by the compiler as `kernel.pack_not_built`.",
        next "Use the full build of Anything2MCP, which has every pack, or a build with the pack's feature; or take the pack's name out of the setting.";
}
