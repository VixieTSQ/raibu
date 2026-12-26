use std::cmp::min;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::io;

use bytes::Buf;
use bytes::BytesMut;
use raibu_shared::convert::IntoUsize64Ext;
use thiserror::Error;
use tokio::io::AsyncRead;
use tokio::io::AsyncWrite;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::select;
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::oneshot;
use tracing::Instrument;
use tracing::Span;
use tracing::debug;
use tracing::instrument;

use crate::chunks;
use crate::chunks::ChunkHeader;
use crate::chunks::Message;
use crate::chunks::chunk_stream_receiver::ChunkStream;
use crate::chunks::chunk_stream_receiver::ClientMessage;
use crate::chunks::chunk_stream_receiver::MAX_ACCEPTABLE_NUMBER_OF_CHUNK_STREAMS;
use crate::chunks::chunk_stream_sender::{self, ServerMessage};
use crate::chunks::handshake::Handshake;
use crate::message::ClientRtmpMessage;
use crate::message::RtmpMessage;
use crate::message::ServerRtmpMessage;
use crate::message::protocol_control_message::ProtocolControlMessage;

struct SenderWork {
    message: ServerRtmpMessage,
}

enum HighPrioritySenderWork {
    Acknowledge {
        sequence_number: u32,
        callback: oneshot::Sender<Result<(), RtmpError>>,
    },
    SendMessageAndClose {
        message: Box<ServerRtmpMessage>,
        callback: oneshot::Sender<()>,
    },
}

struct Sender<Connection> {
    connection: Connection,
    work_queue: mpsc::Receiver<SenderWork>,
    high_priority_work_queue: mpsc::UnboundedReceiver<HighPrioritySenderWork>,
    send_chunk_streams: HashMap<u32, chunk_stream_sender::Send>,
    send_maximum_chunk_size: u32,
}

/// An abstraction over the exchange of messages from and to the client.
pub struct Receiver<Connection> {
    connection: Connection,
    sender: mpsc::UnboundedSender<HighPrioritySenderWork>,
    chunk_streams: HashMap<u32, ChunkStream>,
    buffer: BytesMut,
    max_chunk_size: u32,
    unacknowledged_received_bytes: u32,
    total_received_bytes: u32,
    receive_acknowledgement_window: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct SendHandle {
    sender: mpsc::Sender<SenderWork>,
    high_priority_sender: mpsc::UnboundedSender<HighPrioritySenderWork>,
}

/// Establishes a connection with the client.
///
/// # Errors
///
/// An error may be returned if the client makes a mistake in following the RTMP protocol.
/// You can simply abandon the connection if you get an error.
pub async fn new<ReadHalf: AsyncRead + Unpin + std::marker::Send + 'static>(
    mut write_half: impl AsyncWrite + Unpin + std::marker::Send + 'static,
    mut read_half: ReadHalf,
) -> Result<(SendHandle, Receiver<ReadHalf>), RtmpError> {
    handshake(&mut read_half, &mut write_half).await?;

    let (high_priority_sender_work_queue, high_priority_sender_work_queue_receiver) =
        mpsc::unbounded_channel();

    let receiver = Receiver {
        connection: read_half,
        sender: high_priority_sender_work_queue.clone(),
        chunk_streams: HashMap::new(),
        buffer: BytesMut::new(),
        max_chunk_size: chunks::DEFAULT_MAX_CHUNK_SIZE,
        unacknowledged_received_bytes: 0,
        total_received_bytes: 0,
        receive_acknowledgement_window: None,
    };

    let (sender_work_queue, rx) = mpsc::channel(50);
    let sender = Sender {
        connection: write_half,
        work_queue: rx,
        high_priority_work_queue: high_priority_sender_work_queue_receiver,
        send_chunk_streams: HashMap::new(),
        send_maximum_chunk_size: chunks::DEFAULT_MAX_CHUNK_SIZE,
    };

    tokio::spawn(sender.run().instrument(Span::current()));

    Ok((
        SendHandle {
            sender: sender_work_queue,
            high_priority_sender: high_priority_sender_work_queue,
        },
        receiver,
    ))
}

#[instrument(name = "handshake", level = "debug", skip_all)]
async fn handshake(
    mut read_half: impl AsyncRead + Unpin + std::marker::Send,
    mut write_half: impl AsyncWrite + Unpin + std::marker::Send,
) -> io::Result<()> {
    let mut handshake = Handshake::new();

    while let Some(input) = handshake.get_input_buffer() {
        read_half.read_exact(input).await?;

        if let Some(output) = handshake.on_read() {
            write_half.write_all(output).await?;
        }
    }

    Ok(())
}

impl SendHandle {
    /// Queue up a message to send, waiting if the queue is full.
    ///
    /// # Errors
    ///
    /// Errors if the sender task ended.
    pub async fn send_message(&mut self, message: ServerRtmpMessage) -> Result<(), RtmpError> {
        if !(matches!(
            message,
            ServerRtmpMessage::ExtendedAudio { .. }
                | ServerRtmpMessage::ExtendedVideo { .. }
                | ServerRtmpMessage::Video { .. }
                | ServerRtmpMessage::Audio { .. }
        )) {
            debug!("Sending message: {message:?}");
        }

        self.sender
            .send(SenderWork { message })
            .await
            .map_err(|_| RtmpError::TaskEnded)
    }

    /// Queue up a message to send, returning false if the queue is full.
    ///
    /// # Errors
    ///
    /// Errors if the sender task ended.
    pub fn try_send_message(&mut self, message: &ServerRtmpMessage) -> Result<bool, RtmpError> {
        let res = self.sender.try_send(SenderWork {
            message: message.clone(),
        });

        match res {
            Ok(()) => {
                if !(matches!(message, ServerRtmpMessage::Audio { .. })
                    | matches!(message, ServerRtmpMessage::Video { .. }))
                {
                    debug!("Sending message: {message:?}");
                }

                Ok(true)
            }
            Err(TrySendError::Full(_)) => Ok(false),
            _ => Err(RtmpError::TaskEnded),
        }
    }

    /// Queue up a high priority message to send, waiting if the queue is full.
    /// Then waiting until the message is sent to the client. Then stop the
    /// sender work task.
    ///
    /// # Errors
    ///
    /// Errors if the sender task ended.
    pub async fn send_message_and_close(
        &mut self,
        message: ServerRtmpMessage,
    ) -> Result<(), RtmpError> {
        if !(matches!(message, ServerRtmpMessage::Audio { .. })
            | matches!(message, ServerRtmpMessage::Video { .. }))
        {
            debug!("Sending message: {message:?}");
        }

        let (tx, rx) = oneshot::channel();
        self.high_priority_sender
            .send(HighPrioritySenderWork::SendMessageAndClose {
                message: Box::new(message),
                callback: tx,
            })
            .map_err(|_| RtmpError::TaskEnded)?;

        rx.await.map_err(|_| RtmpError::TaskEnded)?;

        Ok(())
    }
}

impl<Connection: AsyncRead + Unpin + std::marker::Send> Receiver<Connection> {
    /// Waits for a message to be received.
    ///
    /// # Errors
    ///
    /// Errors if the receiver worker task ended.
    #[allow(clippy::missing_panics_doc)]
    pub async fn receive_message(&mut self) -> Result<ClientRtmpMessage, RtmpError> {
        loop {
            if let Some(window_size) = self.receive_acknowledgement_window
                && self.unacknowledged_received_bytes >= window_size
            {
                let (tx, rx) = oneshot::channel();
                self.sender
                    .send(HighPrioritySenderWork::Acknowledge {
                        sequence_number: self.total_received_bytes,
                        callback: tx,
                    })
                    .map_err(|_| RtmpError::TaskEnded)?;

                rx.await.map_err(|_| RtmpError::TaskEnded)??;
                self.unacknowledged_received_bytes = 0;
            }

            let chunk_header = ChunkHeader::deserialize(&mut self.buffer, &self.chunk_streams);

            if let Some(chunk_header) = chunk_header {
                let number_of_chunk_streams = self.chunk_streams.len();
                let chunk_stream = match self
                    .chunk_streams
                    .entry(chunk_header.get_chunk_stream_id())
                {
                    Entry::Occupied(occupied) => occupied.into_mut(),
                    Entry::Vacant(vacant) => {
                        if number_of_chunk_streams >= MAX_ACCEPTABLE_NUMBER_OF_CHUNK_STREAMS {
                            return Err(RtmpError::ChunkStream(chunks::Error::TooManyChunkStreams));
                        }

                        vacant.insert(ChunkStream::new())
                    }
                };

                let mut result = chunk_stream.on_chunk(&chunk_header)?;
                let chunk_buffer = result.get_buffer(self.max_chunk_size);

                let buffer_till_end = self
                    .buffer
                    .split_to(min(chunk_buffer.len(), self.buffer.len()));
                let buffer_till_end_length_bytes = buffer_till_end.len();

                chunk_buffer[..buffer_till_end_length_bytes].copy_from_slice(&buffer_till_end);

                if (chunk_buffer.len() - buffer_till_end_length_bytes) != 0 {
                    self.connection
                        .read_exact(&mut chunk_buffer[buffer_till_end_length_bytes..])
                        .await?;
                }

                if let Some(message) = result.try_get_message()? {
                    match message {
                        ClientMessage::RtmpMessage(message) => break Ok(message),
                        ClientMessage::ProtocolControlMessage(message) => {
                            self.handle_protocol_message(&message);
                        }
                    }
                }
            } else {
                // TODO: What's optimal here?

                self.buffer
                    .reserve(min(self.max_chunk_size.into_usize(), 4096));

                let bytes_read = self
                    .connection
                    .read_buf(&mut self.buffer)
                    .await?
                    .try_into()
                    .unwrap();
                if bytes_read == 0 {
                    return Err(RtmpError::ConnectionClosed);
                }

                self.unacknowledged_received_bytes += bytes_read;
                self.total_received_bytes = self.total_received_bytes.wrapping_add(bytes_read);
            }
        }
    }

    fn handle_protocol_message(&mut self, message: &ProtocolControlMessage) {
        debug!("Received protocol control message: {message:?}");

        match message {
            ProtocolControlMessage::SetChunkSize(size) => {
                self.max_chunk_size = *size;
            }
            ProtocolControlMessage::AbortMessage { chunk_stream_id } => {
                self.chunk_streams.remove(chunk_stream_id);
            }
            ProtocolControlMessage::AcknowledgementWindowSize { window_size } => {
                self.receive_acknowledgement_window = Some(*window_size);
            }
            ProtocolControlMessage::SetPeerBandwidth { .. }
            | ProtocolControlMessage::Acknowledgement { .. } => {
                // We're honestly just gonna ignore acknowledgments.
            }
        }
    }
}

impl<Connection: AsyncWrite + Unpin + std::marker::Send> Sender<Connection> {
    const DESIRED_SEND_CHUNK_SIZE_BYTES: u32 = 4096;

    pub async fn run(mut self) -> Result<(), RtmpError> {
        let set_chunk_size_message = ServerMessage::ProtocolControlMessage(
            ProtocolControlMessage::SetChunkSize(Self::DESIRED_SEND_CHUNK_SIZE_BYTES),
        );
        debug!("Sending message: {set_chunk_size_message:?}");
        self.send_message(set_chunk_size_message).await?;
        self.send_maximum_chunk_size = Self::DESIRED_SEND_CHUNK_SIZE_BYTES;

        loop {
            select! {
                biased;

                maybe_work = self.high_priority_work_queue.recv() => {
                    let Some(work) = maybe_work else {
                        break Err(RtmpError::TaskEnded);
                    };

                    match work {
                        HighPrioritySenderWork::Acknowledge { sequence_number, callback } => {
                            debug!("Sending acknowledgement with sequence number {sequence_number}");
                            let res = self.send_message(ServerMessage::ProtocolControlMessage(ProtocolControlMessage::Acknowledgement {
                                sequence_number
                            })).await;
                            let res_is_err = res.is_err();
                            callback.send(res).map_err(|_| RtmpError::TaskEnded)?;
                            if res_is_err {
                                break Ok(());
                            }
                        },
                        HighPrioritySenderWork::SendMessageAndClose { message, callback } => {
                            let res = self.send_message(ServerMessage::RtmpMessage(*message)).await;
                            callback.send(()).map_err(|()| RtmpError::TaskEnded)?;
                            break res;
                        }
                    }
                },
                maybe_work = self.work_queue.recv() => {
                    let Some(work) = maybe_work else {
                        break Err(RtmpError::TaskEnded);
                    };

                    self.send_message(ServerMessage::RtmpMessage(work.message)).await?;
                }
            };
        }
    }

    async fn send_message(&mut self, message: ServerMessage) -> Result<(), RtmpError> {
        let chunk_stream_id = match message {
            ServerMessage::RtmpMessage(RtmpMessage::Command { .. }) => 3,
            ServerMessage::RtmpMessage(RtmpMessage::Data { .. }) => 4,
            ServerMessage::RtmpMessage(
                RtmpMessage::Audio { .. } | RtmpMessage::ExtendedAudio { .. },
            ) => 5,
            ServerMessage::RtmpMessage(
                RtmpMessage::Video { .. } | RtmpMessage::ExtendedVideo { .. },
            ) => 6,
            ServerMessage::RtmpMessage(RtmpMessage::Aggregate { .. }) => 7,
            ServerMessage::RtmpMessage(RtmpMessage::UserControl(_))
            | Message::ProtocolControlMessage(_) => 2,
        };

        let max_chunk_size = self.send_maximum_chunk_size as usize;
        let chunk_stream = self
            .send_chunk_streams
            .entry(chunk_stream_id)
            .or_insert_with(|| chunk_stream_sender::Send::new(chunk_stream_id));

        let chunks = chunk_stream.encode_message(message, max_chunk_size);

        for mut chunk in chunks {
            while chunk.has_remaining() {
                self.connection.write_all_buf(&mut chunk).await?;
            }
        }

        Ok(())
    }
}

#[derive(Error, Debug)]
pub enum RtmpError {
    #[error("One of the worker tasks ended prematurely")]
    TaskEnded,

    #[error("Connection was prematurely closed by client")]
    ConnectionClosed,

    #[error(transparent)]
    ChunkStream(#[from] chunks::Error),

    #[error(transparent)]
    Io(#[from] std::io::Error),
}
