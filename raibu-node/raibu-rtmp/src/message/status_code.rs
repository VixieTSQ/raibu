use crate::amf;

#[derive(Debug, Clone)]
pub enum StatusCode {
    /// Packet encoded in an unidentified format.
    ConnectionCallBadVersion,

    /// The `NetConnection.call()` method was not able to invoke
    /// the server-side method or command.
    ConnectionCallFailed,

    /// An Action Message Format (AMF) operation is prevented
    /// for security reasons. Either the AMF URL is not in the
    /// same domain as the file containing the code calling the
    /// `NetConnection.call()` method, or the AMF server does not
    /// have a policy file that trusts the domain of the the file
    /// containing the code calling the `NetConnection.call()` method.
    ConnectionCallProhibited,

    /// The server-side application is shutting down.
    ConnectionConnectAppShutdown,

    /// The connection was closed successfully.
    ConnectionConnectClosed,

    /// The connection attempt failed.
    ConnectionConnectFailed,

    /// Server disconnected the client because the client was idle
    /// longer than the configured value for <MaxIdleTime>
    ConnectionConnectIdleTimeout,

    /// The application name specified in the call to
    /// `NetConnection.connect()` is invalid.
    ConnectionConnectInvalidApp,

    /// Flash Player has detected a network change, for example, a
    /// dropped wireless connection, a successful wireless
    /// connection, or a network cable loss.
    ConnectionConnectNetworkChange,

    /// The connection attempt did not have permission to access
    /// the application.
    ConnectionConnectRejected,

    /// The connection attempt succeeded.
    ConnectionConnectSuccess,

    /// Flash Player is not receiving data quickly enough to fill the
    /// buffer. Data flow is interrupted until the buffer refills,
    /// at which time a NetStream.Buffer.Full message is sent and the
    /// stream begins playing again.
    StreamBufferEmpty,

    /// Data has finished streaming, and the remaining buffer is emptied.
    StreamBufferFlush,

    /// The buffer is full and the stream begins playing.
    StreamBufferFull,

    /// An error has occurred for a reason other than those listed in
    /// other event variants.
    StreamFailed,

    /// The stream is paused.
    StreamPausedNotify,

    /// The initial publish to a stream is sent to all subscribers.
    StreamPlayPublishNotify,

    /// Caused by a play list reset.
    StreamPlayReset,

    /// Playback has started.
    StreamPlayStart,

    /// Playback has stopped.
    StreamPlayStop,

    /// The file passed to the `NetStream.play()` method can't be found.
    StreamPlayStreamNotFound,

    /// The server received the command to transition to another stream
    /// as a result of bitrate stream switching. This code indicates a
    /// success status event for the `NetStream.play2()` call to initiate
    /// a stream switch.
    StreamPlayTransition,

    /// An unpublish from a stream is sent to all subscribers.
    StreamPlayUnpublishNotify,

    /// The application does not detect any supported tracks (video, audio
    /// or data) and will not try to play the file.
    StreamPlayNoSupportedTrackFound,

    /// Attempt to publish a stream which is already being
    /// published by someone else.
    StreamPublishBadName,

    /// The publisher of the stream is idle and not transmitting data.
    StreamPublishIdle,

    /// Publish was successful.
    StreamPublishStart,

    /// The seek fails, which happens if the stream is not seekable.
    StreamSeekFailed,

    /// For video downloaded progressively, the user has tried to
    /// seek or play past the end of the video data that has
    /// downloaded thus far, or past the end of the video once the
    /// entire file has downloaded. Contains time code that indicates
    /// the last valid time to which the user can seek.
    StreamSeekInvalidTime(f64),

    /// The seek operation is complete.
    StreamSeekNotify,

    /// The stream is resumed.
    StreamUnpauseNotify,

    /// The unpublish operation was successful.
    StreamUnpublishSuccess,
}

#[derive(Debug)]
pub enum Level {
    Status,
    Error,
}

impl StatusCode {
    #[must_use]
    pub fn code(&self) -> amf::String {
        match self {
            Self::ConnectionCallBadVersion => "NetConnection.Call.BadVersion",
            Self::ConnectionCallFailed => "NetConnection.Call.Failed",
            Self::ConnectionCallProhibited => "NetConnection.Call.Prohibited",
            Self::ConnectionConnectAppShutdown => "NetConnection.Connect.AppShutdown",
            Self::ConnectionConnectClosed => "NetConnection.Connect.Closed",
            Self::ConnectionConnectFailed => "NetConnection.Connect.Failed",
            Self::ConnectionConnectIdleTimeout => "NetConnection.Connect.IdleTimeout",
            Self::ConnectionConnectInvalidApp => "NetConnection.Connect.InvalidApp",
            Self::ConnectionConnectNetworkChange => "NetConnection.Connect.NetworkChange",
            Self::ConnectionConnectRejected => "NetConnection.Connect.Rejected",
            Self::ConnectionConnectSuccess => "NetConnection.Connect.Success",
            Self::StreamBufferEmpty => "NetStream.Buffer.Empty",
            Self::StreamBufferFlush => "NetStream.Buffer.Flush",
            Self::StreamBufferFull => "NetStream.Buffer.Full",
            Self::StreamFailed => "NetStream.Failed",
            Self::StreamPausedNotify => "NetStream.Pause.Notify",
            Self::StreamPlayPublishNotify => "NetStream.Play.PublishNotify",
            Self::StreamPlayReset => "NetStream.Play.Reset",
            Self::StreamPlayStart => "NetStream.Play.Start",
            Self::StreamPlayStop => "NetStream.Play.Stop",
            Self::StreamPlayStreamNotFound => "NetStream.Play.StreamNotFound",
            Self::StreamPlayTransition => "NetStream.Play.Transition",
            Self::StreamPlayUnpublishNotify => "NetStream.Play.UnpublishNotify",
            Self::StreamPlayNoSupportedTrackFound => "NetStream.Play.NoSupportedTrackFound",
            Self::StreamPublishBadName => "NetStream.Publish.BadName",
            Self::StreamPublishIdle => "NetStream.Publish.Idle",
            Self::StreamPublishStart => "NetStream.Publish.Start",
            Self::StreamSeekFailed => "NetStream.Seek.Failed",
            Self::StreamSeekInvalidTime(_) => "NetStream.Seek.InvalidTime",
            Self::StreamSeekNotify => "NetStream.Seek.Notify",
            Self::StreamUnpauseNotify => "NetStream.Unpause.Notify",
            Self::StreamUnpublishSuccess => "NetStream.Unpublish.Success",
        }
        .into()
    }

    #[must_use]
    pub const fn level(&self) -> Level {
        match self {
            Self::ConnectionCallFailed
            | Self::ConnectionCallBadVersion
            | Self::ConnectionCallProhibited
            | Self::ConnectionConnectAppShutdown
            | Self::ConnectionConnectInvalidApp
            | Self::ConnectionConnectFailed
            | Self::StreamFailed
            | Self::StreamPlayStreamNotFound
            | Self::StreamPublishBadName
            | Self::StreamSeekFailed
            | Self::StreamSeekInvalidTime(_)
            | Self::ConnectionConnectRejected => Level::Error,
            Self::ConnectionConnectClosed
            | Self::ConnectionConnectIdleTimeout
            | Self::ConnectionConnectNetworkChange
            | Self::StreamBufferEmpty
            | Self::StreamBufferFlush
            | Self::StreamBufferFull
            | Self::StreamPausedNotify
            | Self::StreamPlayPublishNotify
            | Self::StreamPlayReset
            | Self::StreamPlayStart
            | Self::StreamPlayStop
            | Self::StreamPlayTransition
            | Self::StreamPlayUnpublishNotify
            | Self::StreamPlayNoSupportedTrackFound
            | Self::StreamPublishIdle
            | Self::StreamPublishStart
            | Self::StreamSeekNotify
            | Self::StreamUnpauseNotify
            | Self::StreamUnpublishSuccess
            | Self::ConnectionConnectSuccess => Level::Status,
        }
    }
}

impl Level {
    #[must_use]
    pub fn serialize(self) -> amf::String {
        match self {
            Self::Status => "status".into(),
            Self::Error => "error".into(),
        }
    }
}
