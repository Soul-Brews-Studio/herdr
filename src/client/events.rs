use super::*;

/// Internal events for the client event loop.
pub(super) enum ClientLoopEvent {
    #[cfg(unix)]
    StdinInput(Vec<u8>),
    #[cfg(unix)]
    PixelMouse(Vec<u8>, crate::input::mouse::HostGeometry),
    #[cfg(unix)]
    DirectGraphicsResponse(direct_graphics::Response),
    #[cfg(windows)]
    StdinEvents(Vec<crate::protocol::ClientInputEvent>),
    #[cfg(windows)]
    NotificationActivated(shell::ClientSystemNotificationTarget),
    Resize(u16, u16, u32, u32, bool),
    TerminalUnavailable(io::Error),
    ServerMessage {
        endpoint_id: endpoint::ClientEndpointId,
        generation: u64,
        message: Box<ServerMessage>,
    },
    ServerDisconnected {
        endpoint_id: endpoint::ClientEndpointId,
        generation: u64,
    },
    EndpointSupervisor(endpoint::EndpointSupervisorEvent),
    EndpointCatalog(Result<Vec<endpoint::SavedSshEndpoint>, String>),
    /// Folded machines read back from this client's preferences file.
    MachineFolds(Vec<String>),
    /// Folded space groups read back from this client's preferences file.
    GroupFolds(shell::preferences::SavedGroupFolds),
    HostPower(crate::platform::HostPowerEvent),
    ActivateEndpoint {
        endpoint_id: endpoint::ClientEndpointId,
        target: Option<shell::ClientEndpointFocusTarget>,
        /// A superseded handoff deliberately starts a fresh target-on epoch even when source and
        /// latest target have the same identity after restoration.
        force: bool,
    },
    Timer,
}

impl ClientLoopEvent {
    pub(super) fn name(&self) -> &'static str {
        match self {
            #[cfg(unix)]
            Self::StdinInput(_) => "input",
            #[cfg(unix)]
            Self::PixelMouse(..) => "mouse",
            #[cfg(unix)]
            Self::DirectGraphicsResponse(_) => "graphics_response",
            #[cfg(windows)]
            Self::StdinEvents(_) => "input",
            #[cfg(windows)]
            Self::NotificationActivated(_) => "notification",
            Self::Resize(..) => "resize",
            Self::TerminalUnavailable(_) => "terminal_unavailable",
            Self::ServerMessage { .. } => "server_message",
            Self::ServerDisconnected { .. } => "server_disconnected",
            Self::EndpointSupervisor(_) => "machine_connection",
            Self::EndpointCatalog(_) => "machine_list",
            Self::MachineFolds(_) | Self::GroupFolds(_) => "folds",
            Self::HostPower(_) => "host_power",
            Self::ActivateEndpoint { .. } => "switch_machine",
            Self::Timer => "timer",
        }
    }
}
