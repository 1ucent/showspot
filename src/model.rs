use serde::{Deserialize, Deserializer};

/// PowerShell's ConvertTo-Json turns single-element arrays into bare objects,
/// so every list field accepts either shape. `Many` must be tried first:
/// a struct with `#[serde(default)]` would otherwise happily deserialize from
/// an empty array as a default value.
fn de_one_or_many<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany<T> {
        Many(Vec<T>),
        One(T),
    }
    Ok(match Option::<OneOrMany<T>>::deserialize(d)? {
        None => Vec::new(),
        Some(OneOrMany::Many(v)) => v,
        Some(OneOrMany::One(v)) => vec![v],
    })
}

/// Deserializes `null` / missing as the default value.
fn de_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub ok: bool,
    pub generated_at: String,
    #[serde(deserialize_with = "de_default")]
    pub status: StatusInfo,
    #[serde(deserialize_with = "de_default")]
    pub hotspot: HotspotInfo,
    #[serde(deserialize_with = "de_default")]
    pub info: MachineInfo,
    #[serde(deserialize_with = "de_default")]
    pub stats: StatsInfo,
    #[serde(deserialize_with = "de_one_or_many")]
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StatusInfo {
    /// "on" | "error" | "" while loading
    pub state: String,
    /// 0 ok, 1 disabled by owner, 2 failed to initialize network, 3 parent wifi unavailable
    pub error_code: u32,
    pub error_text: String,
    pub tethering_state: String,
    pub parent_connected: bool,
    pub parent_ssid: String,
    pub computer_name: String,
    pub elevated: bool,
    /// true while ultra mode is engaged (only the hotspot stays up)
    pub ultra_active: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ClientInfo {
    pub mac: String,
    pub name: String,
    pub ip: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HotspotInfo {
    pub ssid: String,
    pub passphrase: String,
    pub qr_payload: String,
    pub max_clients: u32,
    pub client_count: u32,
    #[serde(deserialize_with = "de_one_or_many")]
    pub clients: Vec<ClientInfo>,
    pub tethering_state: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MachineInfo {
    pub adapter_name: String,
    pub adapter_description: String,
    pub adapter_mac: String,
    pub adapter_driver: String,
    pub adapter_speed: String,
    pub adapter_status: String,
    pub uptime_seconds: u64,
    pub computer_model: String,
    pub computer_name: String,
    pub windows_version: String,
    pub password: String,
    pub max_peers: u32,
    pub max_peers_registry: u32,
    pub parent_ssid: String,
    /// -1 / absent when the machine has no battery
    pub battery_percent: Option<i32>,
    pub battery_state: String,
    pub battery_charging: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SliceInfo {
    pub label: String,
    pub mac: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StatsInfo {
    pub estimated: bool,
    pub total_bytes: u64,
    pub session_active: bool,
    #[serde(deserialize_with = "de_one_or_many")]
    pub slices: Vec<SliceInfo>,
    /// all-time bytes from the analytics store (%LOCALAPPDATA%\Showspot\analytics.json)
    pub lifetime_bytes: u64,
    pub sessions_count: u32,
}

/// JSON returned by the `set-*.ps1` settings scripts.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ApplyResult {
    pub ok: bool,
    pub action: String,
    pub error: String,
    pub message: String,
    pub registry_written: bool,
    pub registry_error: String,
    pub hotspot_state: String,
    pub effective_max: u32,
    /// true when the limit was pushed past the standard 8 ("bump it up" mode)
    pub bumped: bool,
}
