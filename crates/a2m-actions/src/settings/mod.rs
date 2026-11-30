//! The settings: one schema, eight layers, and for every value the layer it
//! came from (spec section 226, decision 0066).

mod keeper;
mod load;
mod schema;

pub use keeper::{InstallationKeeper, runs_as_administrator, system_installation_folder};

pub use load::{
    AutonomyFile, Entry, Layer, Overridden, PROJECT_FILE_NAME, PresetInfo, SETTINGS_FILE_NAME,
    Settings, SourceFile, Sources,
};
pub use schema::{
    BuiltInPreset, DOORS, DefaultValue, Effective, Kind, PRESETS, PROFILES, SCHEMA, Safer, Scope,
    SettingDef, TOOLSETS, find,
};
