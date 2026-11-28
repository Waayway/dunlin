use discord_rich_presence::activity::{Activity, Assets, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

use crate::presence::activity::PresenceActivity;
use crate::presence::backend::PresenceBackend;
use crate::presence::config::PresenceConfig;
use crate::presence::error::PresenceError;

const APP_ID_VAR: &str = "DUNLIN_DISCORD_APP_ID";

/// The Discord application id, from the config or `DUNLIN_DISCORD_APP_ID`.
///
/// The owner has not registered an application yet, so there is nothing to compile in:
/// without an id, presence stays off with a clear `NotConfigured`.
pub fn app_id_from_env(config: &PresenceConfig) -> Result<String, PresenceError> {
    let from_config = config.app_id.trim();
    if !from_config.is_empty() {
        return Ok(from_config.to_string());
    }
    let from_env = std::env::var(APP_ID_VAR).unwrap_or_default();
    let from_env = from_env.trim();
    if from_env.is_empty() {
        return Err(PresenceError::NotConfigured);
    }
    Ok(from_env.to_string())
}

/// The real backend: Discord's local IPC socket through `discord-rich-presence`.
pub struct DiscordBackend {
    client: DiscordIpcClient,
    connected: bool,
}

impl DiscordBackend {
    pub fn new(app_id: &str) -> Self {
        Self {
            client: DiscordIpcClient::new(app_id),
            connected: false,
        }
    }

    /// The name of the environment variable, for documentation and error messages.
    pub fn app_id_var() -> &'static str {
        APP_ID_VAR
    }
}

impl PresenceBackend for DiscordBackend {
    fn connect(&mut self) -> Result<(), PresenceError> {
        if self.connected {
            self.close();
        }
        self.client
            .connect()
            .map_err(|err| PresenceError::NotConnected(err.to_string()))?;
        self.connected = true;
        Ok(())
    }

    fn set_activity(&mut self, activity: &PresenceActivity) -> Result<(), PresenceError> {
        let mut payload = Activity::new()
            .details(activity.details.as_str())
            .state(activity.state.as_str());
        if !activity.large_image.is_empty() || !activity.large_text.is_empty() {
            let mut assets = Assets::new();
            if !activity.large_image.is_empty() {
                assets = assets.large_image(activity.large_image.as_str());
            }
            if !activity.large_text.is_empty() {
                assets = assets.large_text(activity.large_text.as_str());
            }
            payload = payload.assets(assets);
        }
        if !activity.timestamps.is_empty() {
            let mut timestamps = Timestamps::new();
            if let Some(start) = activity.timestamps.start {
                timestamps = timestamps.start(i64::try_from(start).unwrap_or_default());
            }
            if let Some(end) = activity.timestamps.end {
                timestamps = timestamps.end(i64::try_from(end).unwrap_or_default());
            }
            payload = payload.timestamps(timestamps);
        }
        self.client.set_activity(payload).map_err(|err| {
            self.connected = false;
            PresenceError::Update(err.to_string())
        })
    }

    fn clear_activity(&mut self) -> Result<(), PresenceError> {
        self.client.clear_activity().map_err(|err| {
            self.connected = false;
            PresenceError::Update(err.to_string())
        })
    }

    fn close(&mut self) {
        if let Err(err) = self.client.close() {
            tracing::debug!(%err, "closing the Discord connection failed");
        }
        self.connected = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_id_in_the_config_wins() {
        let config = PresenceConfig {
            app_id: "  123456789  ".to_string(),
            ..PresenceConfig::default()
        };
        assert_eq!(app_id_from_env(&config).unwrap(), "123456789");
    }

    #[test]
    fn no_app_id_anywhere_is_not_configured() {
        // The test host has no `DUNLIN_DISCORD_APP_ID`; if a developer's shell does, this
        // is still the documented fallback order, so accept their id as well.
        let config = PresenceConfig::default();
        match app_id_from_env(&config) {
            Err(PresenceError::NotConfigured) => {}
            Ok(id) => assert_eq!(id, std::env::var(APP_ID_VAR).unwrap_or_default().trim()),
            Err(other) => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn the_env_var_name_is_the_documented_one() {
        assert_eq!(DiscordBackend::app_id_var(), "DUNLIN_DISCORD_APP_ID");
    }

    #[test]
    fn connecting_without_discord_running_is_an_error_not_a_panic() {
        let mut backend = DiscordBackend::new("000000000000000000");
        // No Discord on a build host: this must report, not panic or hang.
        match backend.connect() {
            Err(PresenceError::NotConnected(_)) => {}
            Err(other) => panic!("unexpected error: {other}"),
            Ok(()) => {
                // A developer machine with Discord running: clean up again.
                backend.close();
            }
        }
    }
}
