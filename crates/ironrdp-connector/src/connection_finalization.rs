use core::mem;

use ironrdp_core::WriteBuf;
use ironrdp_pdu::PduHint;
use ironrdp_pdu::rdp::capability_sets::SERVER_CHANNEL_ID;
use ironrdp_pdu::rdp::headers::{ShareDataPdu, ShareDataPduType};
use ironrdp_pdu::rdp::{finalization_messages, server_error_info};
use tracing::{debug, warn};

use crate::connection_activation::PendingSessionInfo;

use crate::{
    ConnectorError, ConnectorErrorExt as _, ConnectorResult, MonotonicInstant, Sequence, State, Written, general_err,
    reason_err,
};

#[derive(Default, Debug, Copy, Clone)]
#[non_exhaustive]
pub enum ConnectionFinalizationState {
    #[default]
    Consumed,

    SendSynchronize,
    SendControlCooperate,
    SendRequestControl,
    SendFontList,

    WaitForResponse,

    Finished,
}

impl State for ConnectionFinalizationState {
    fn name(&self) -> &'static str {
        match self {
            Self::Consumed => "Consumed",
            Self::SendSynchronize => "SendSynchronize",
            Self::SendControlCooperate => "SendControlCooperate",
            Self::SendRequestControl => "SendRequestControl",
            Self::SendFontList => "SendFontList",
            Self::WaitForResponse => "WaitForResponse",
            Self::Finished => "Finished",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, Self::Finished)
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug, Clone)]
#[expect(
    clippy::partial_pub_fields,
    reason = "legacy state fields remain public while queued credentials are released only after finalization"
)]
pub struct ConnectionFinalizationSequence {
    pub state: ConnectionFinalizationState,
    pub io_channel_id: u16,
    pub user_channel_id: u16,
    pub share_id: u32,
    pub(crate) pending_session_info: PendingSessionInfo,
    pub monitor_layout: Option<finalization_messages::MonitorLayoutPdu>,
}

impl ConnectionFinalizationSequence {
    /// Transfers notifications received before finalization completed.
    pub fn take_session_info(&mut self) -> PendingSessionInfo {
        if self.state.is_terminal() {
            mem::take(&mut self.pending_session_info)
        } else {
            PendingSessionInfo::default()
        }
    }

    pub fn new(io_channel_id: u16, user_channel_id: u16, share_id: u32) -> Self {
        Self {
            state: ConnectionFinalizationState::SendSynchronize,
            io_channel_id,
            user_channel_id,
            share_id,
            monitor_layout: None,
            pending_session_info: PendingSessionInfo::default(),
        }
    }
}

impl Sequence for ConnectionFinalizationSequence {
    fn next_pdu_hint(&self) -> Option<&dyn PduHint> {
        match self.state {
            ConnectionFinalizationState::Consumed => None,
            ConnectionFinalizationState::SendSynchronize => None,
            ConnectionFinalizationState::SendControlCooperate => None,
            ConnectionFinalizationState::SendRequestControl => None,
            ConnectionFinalizationState::SendFontList => None,
            ConnectionFinalizationState::WaitForResponse => Some(&ironrdp_pdu::X224_HINT),
            ConnectionFinalizationState::Finished => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }

    fn step(
        &mut self,
        input: &[u8],
        _received_at: Option<MonotonicInstant>,
        output: &mut WriteBuf,
    ) -> ConnectorResult<Written> {
        let result = (|| {
            let (written, next_state) = match mem::take(&mut self.state) {
                ConnectionFinalizationState::Consumed => {
                    return Err(general_err!(
                        "connection finalization sequence state is consumed (this is a bug)",
                    ));
                }

                ConnectionFinalizationState::SendSynchronize => {
                    let message = ShareDataPdu::Synchronize(finalization_messages::SynchronizePdu {
                        target_user_id: self.user_channel_id,
                    });

                    debug!(?message, "Send");

                    let written = ironrdp_pdu::rdp::headers::encode_share_data(
                        self.user_channel_id,
                        self.io_channel_id,
                        self.share_id,
                        message,
                        output,
                    )
                    .map_err(ConnectorError::encode)?;

                    (
                        Written::from_size(written)?,
                        ConnectionFinalizationState::SendControlCooperate,
                    )
                }

                ConnectionFinalizationState::SendControlCooperate => {
                    let message = ShareDataPdu::Control(finalization_messages::ControlPdu {
                        action: finalization_messages::ControlAction::Cooperate,
                        grant_id: 0,
                        control_id: 0,
                    });

                    debug!(?message, "Send");

                    let written = ironrdp_pdu::rdp::headers::encode_share_data(
                        self.user_channel_id,
                        self.io_channel_id,
                        self.share_id,
                        message,
                        output,
                    )
                    .map_err(ConnectorError::encode)?;

                    (
                        Written::from_size(written)?,
                        ConnectionFinalizationState::SendRequestControl,
                    )
                }

                ConnectionFinalizationState::SendRequestControl => {
                    let message = ShareDataPdu::Control(finalization_messages::ControlPdu {
                        action: finalization_messages::ControlAction::RequestControl,
                        grant_id: 0,
                        control_id: 0,
                    });

                    debug!(?message, "Send");

                    let written = ironrdp_pdu::rdp::headers::encode_share_data(
                        self.user_channel_id,
                        self.io_channel_id,
                        self.share_id,
                        message,
                        output,
                    )
                    .map_err(ConnectorError::encode)?;

                    (Written::from_size(written)?, ConnectionFinalizationState::SendFontList)
                }

                ConnectionFinalizationState::SendFontList => {
                    let message = ShareDataPdu::FontList(finalization_messages::FontPdu::default());

                    debug!(?message, "Send");

                    let written = ironrdp_pdu::rdp::headers::encode_share_data(
                        self.user_channel_id,
                        self.io_channel_id,
                        self.share_id,
                        message,
                        output,
                    )
                    .map_err(ConnectorError::encode)?;

                    (
                        Written::from_size(written)?,
                        ConnectionFinalizationState::WaitForResponse,
                    )
                }

                ConnectionFinalizationState::WaitForResponse => {
                    let ctx = ironrdp_pdu::mcs::decode_send_data_indication(input).map_err(ConnectorError::decode)?;
                    let ctx = ironrdp_pdu::rdp::headers::decode_share_data(ctx).map_err(ConnectorError::decode)?;

                    debug!(pdu = ctx.pdu.as_short_name(), "Received connection finalization PDU");

                    let next_state = match ctx.pdu {
                        ShareDataPdu::Synchronize(_) => {
                            debug!("Server Synchronize");
                            ConnectionFinalizationState::WaitForResponse
                        }
                        ShareDataPdu::SaveSessionInfo(message) => {
                            self.pending_session_info.push(message)?;
                            ConnectionFinalizationState::WaitForResponse
                        }
                        ShareDataPdu::Control(control_pdu) => {
                            validate_server_control(&control_pdu, self.user_channel_id)?;
                            ConnectionFinalizationState::WaitForResponse
                        }
                        ShareDataPdu::ServerSetErrorInfo(server_error_info::ServerSetErrorInfoPdu(error_info)) => {
                            match error_info {
                                server_error_info::ErrorInfo::ProtocolIndependentCode(
                                    server_error_info::ProtocolIndependentCode::None,
                                ) => ConnectionFinalizationState::WaitForResponse,
                                _ => {
                                    return Err(reason_err!(
                                        "ServerSetErrorInfo",
                                        "server returned error info: {}",
                                        error_info.description()
                                    ));
                                }
                            }
                        }
                        ShareDataPdu::MonitorLayout(monitor_layout) => {
                            self.monitor_layout = Some(monitor_layout);
                            ConnectionFinalizationState::WaitForResponse
                        }
                        ShareDataPdu::StatusInfoPdu(data) => {
                            log_server_status(&data);
                            ConnectionFinalizationState::WaitForResponse
                        }
                        ShareDataPdu::Update(_)
                        | ShareDataPdu::Pointer(_)
                        | ShareDataPdu::PlaySound(_)
                        | ShareDataPdu::Compressed {
                            pdu_type: ShareDataPduType::Update | ShareDataPduType::Pointer | ShareDataPduType::PlaySound,
                            ..
                        } => {
                            // Some servers (e.g. xrdp) start sending graphics
                            // and auxiliary output before the Font Map PDU
                            // completes the finalization sequence, which is
                            // especially visible right after a Deactivate All
                            // PDU (dynamic desktop resize). The graphical
                            // output is superseded by a full redraw once the
                            // reactivation finishes, so discard it and keep
                            // waiting for the remaining finalization PDUs.
                            debug!("Ignoring output PDU during connection finalization");
                            ConnectionFinalizationState::WaitForResponse
                        }
                        ShareDataPdu::FontMap(_) => {
                            // https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-rdpbcgr/023f1e69-cfe8-4ee6-9ee0-7e759fb4e4ee
                            //
                            // Once the client has sent the Confirm Active PDU, it can start
                            // sending mouse and keyboard input to the server, and upon receipt
                            // of the Font List PDU the server can start sending graphics
                            // output to the client.

                            ConnectionFinalizationState::Finished
                        }
                        pdu => {
                            // The client has already sent the Font List PDU, so
                            // every server PDU at this point is informational
                            // and requires no action to complete the
                            // finalization sequence. Real-world servers (e.g.
                            // xrdp) interleave arbitrary output and auxiliary
                            // PDUs here, especially right after a Deactivate
                            // All PDU emitted for a dynamic desktop resize;
                            // aborting the whole session on them is neither
                            // required by the protocol nor interoperable.
                            warn!(
                                pdu = pdu.as_short_name(),
                                "Ignoring unexpected PDU during connection finalization"
                            );
                            ConnectionFinalizationState::WaitForResponse
                        }
                    };

                    (Written::Nothing, next_state)
                }

                ConnectionFinalizationState::Finished => return Err(general_err!("finalization already finished")),
            };

            self.state = next_state;

            Ok(written)
        })();
        if result.is_err() {
            self.pending_session_info = PendingSessionInfo::default();
            self.state = ConnectionFinalizationState::Consumed;
        }
        result
    }
}

/// Logs a [2.2.5.2] Server Status Info PDU received before the session is active.
///
/// The client announces support for this PDU in its early capability flags, and accepts it after licensing: before
/// the Demand Active PDU, for example while a broker starts the virtual machine that will host the session, and
/// during the connection finalization.
/// Like FreeRDP's `rdp_client_connect_license`, the licensing exchange accepts only licensing PDUs.
/// It only informs the client, so a malformed one is logged and skipped, as the session does once it is active.
/// A server can report several statuses in a row, so they are logged at debug level.
///
/// [2.2.5.2]: https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-rdpbcgr/21cda270-0923-4302-898a-1b89f4c4904d
pub(crate) fn log_server_status(data: &[u8]) {
    match ironrdp_core::decode::<ironrdp_pdu::rdp::server_notifications::StatusInfoPdu>(data) {
        Ok(pdu) => debug!(
            status_code = format_args!("{:#010x}", pdu.status_code.0),
            description = pdu.status_code.description().unwrap_or("unknown status"),
            "Server status"
        ),
        Err(error) => warn!(%error, "Ignored malformed Server Status Info PDU"),
    }
}

/// Accepts only server control actions, preserving advisory field checks.
pub(crate) fn validate_server_control(
    control_pdu: &finalization_messages::ControlPdu,
    user_channel_id: u16,
) -> ConnectorResult<()> {
    match control_pdu.action {
        finalization_messages::ControlAction::Cooperate => {
            if control_pdu.grant_id == 0 && control_pdu.control_id == 0 {
                debug!("Server Control (Cooperate)");
            } else {
                warn!(
                    control_pdu.grant_id,
                    control_pdu.control_id,
                    user_channel_id,
                    "Server Control (Cooperate) has non-zero grant_id or control_id",
                );
            }
        }
        finalization_messages::ControlAction::GrantedControl => {
            debug!(
                control_pdu.grant_id,
                control_pdu.control_id, user_channel_id, SERVER_CHANNEL_ID
            );

            if control_pdu.grant_id != user_channel_id {
                warn!(
                    "Server Control (Granted Control) had invalid grant_id, expected {}, but got {}",
                    user_channel_id, control_pdu.grant_id
                );
            }

            if control_pdu.control_id != u32::from(SERVER_CHANNEL_ID) {
                warn!(
                    "Server Control (Granted Control) had invalid control_id, expected {}, but got {}",
                    SERVER_CHANNEL_ID, control_pdu.control_id
                );
            }
        }
        _ => return Err(general_err!("unexpected control action")),
    }
    Ok(())
}
