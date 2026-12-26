use std::{
    io::IoSlice,
    mem,
    ops::ControlFlow,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

use bytes::{Buf, BufMut, Bytes, BytesMut};
use futures::{future::OptionFuture, ready, Stream, StreamExt};
use raibu_rtp::{codecs::RtpPacket, rtcp};
use raibu_shared::{arc_iterator::ArcIterator, convert::IntoUsize64Ext};
use routes::route;
use rtsp_types::StatusCode;
use thiserror::Error;
use tokio::{
    io::{self, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{
        tcp::{OwnedReadHalf, OwnedWriteHalf},
        TcpStream,
    },
};

use tracing::{debug, warn};

use crate::{
    protocols::NodeContext,
    streams::{
        track_description::{
            sequence::{
                AudioSequencePlayerAsRtpPackets, VideoSequencePlayer,
                VideoSequencePlayerAsRtpPackets,
            },
            VideoTrackDescription,
        },
        viewer_count::ViewerCountAllocation,
    },
};

mod request_ctx;
mod routes;

pub use request_ctx::{RequestCtx, RequestCtxError, ResponseBuilder};

// TODO: FFmpeg will occasionally say that they get non-monotonic decoding times from
// us. Might be just a problem with the input actually.

// TODO: I don't believe BYEs are sent properly.

// TODO: VLC will error out because it expects a session back on `SETUP` requests

pub struct Connection {
    read_half: OwnedReadHalf,
    write_half: OwnedWriteHalf,
    write_buffer: BytesMut,
    node_context: NodeContext,
    state: State,
}

impl Connection {
    pub async fn accept(node_context: NodeContext, connection: TcpStream) -> Result<(), Error> {
        let (read_half, write_half) = connection.into_split();

        let mut this = Self {
            read_half,
            write_half,
            write_buffer: BytesMut::new(),
            node_context,
            state: State::default(),
        };

        this.run().await?;

        Ok(())
    }

    const MAX_RECEIVING_MESSAGE_SIZE_BYTES: usize = 750;
    async fn run(&mut self) -> Result<(), Error> {
        let mut buffer = BytesMut::with_capacity(Self::MAX_RECEIVING_MESSAGE_SIZE_BYTES);

        loop {
            if let State::Playing {
                stream_name,
                video,
                audio,
                viewer_count,
                ..
            } = &mut self.state
            {
                let next_playing_message = async {
                    loop {
                        break tokio::select! {
                            Some(result) = OptionFuture::from(video.as_mut().map(|video| video.next())) => {
                                if let Some(packet) = result {
                                    Some(packet)
                                } else {
                                    if let Some(stream) = self.node_context.streams.get_stream(stream_name) {
                                        let video = video.as_mut().unwrap();
                                        let stream_video = stream.video.read();

                                        // TODO: What if different viewer_allocation
                                        match (&*stream_video, &mut *video.player) {
                                            (VideoTrackDescription::Av1(description), VideoSequencePlayer::Av1(old_sequence)) => {
                                                *old_sequence = description.sequence.play();

                                                continue;
                                            },
                                            (VideoTrackDescription::Avc(description), VideoSequencePlayer::Avc(old_sequence)) => {
                                                *old_sequence = description.sequence.play();

                                                continue;
                                            },
                                            _ => {}
                                        }
                                    }

                                    let video = mem::take(video).unwrap();


                                    if let Some(packet) = video.bye() {
                                        Some(packet)
                                    } else {
                                        continue;
                                    }
                                }
                            }

                            Some(result) = OptionFuture::from(audio.as_mut().map(|audio| audio.next())) => {
                                if let Some(packet) = result {
                                    Some(packet)
                                } else {
                                    // We don't check for an update sequence here because audio codecs
                                    // have no way to have their configuration updated in-band.

                                    let audio = mem::take(audio).unwrap();

                                    // TODO: This is weird. In this case, the stream might not actually be ending,
                                    // so the video sequence might just keep going and going, even cross sequences.
                                    // but it is desirable not to immediately end the stream... Might have to keep
                                    // track of what timestamp it ended at :(.
                                    if let Some(packet) = audio.bye() {
                                        Some(packet)
                                    } else {
                                        continue;
                                    }
                                }
                            }

                            else =>  {
                                None
                            }
                        };
                    }
                };

                tokio::select! {
                    biased;

                    () = self.node_context.cancel.cancelled() => {
                        break Ok(());
                    }

                    () = viewer_count.on_stop() => {
                        // TODO: But this DOES end the stream immediately, which defeats
                        // the point a bit.

                        if let Some((channel, packet)) = video.take().and_then(Sequence::bye) {
                            let header = Self::get_interleaved_prefix(channel, packet.remaining() as u16);

                            Self::write_all_vectored(
                                &mut self.write_half,
                                &mut [IoSlice::new(&header), IoSlice::new(&packet)],
                            ).await?;
                        }

                        if let Some((channel, packet)) = audio.take().and_then(Sequence::bye) {
                            let header = Self::get_interleaved_prefix(channel, packet.remaining() as u16);

                            Self::write_all_vectored(
                                &mut self.write_half,
                                &mut [IoSlice::new(&header), IoSlice::new(&packet)],
                            ).await?;
                        }

                        self.state = State::Init;

                        break Ok(());
                    }

                    result = self.read_half.read_buf(&mut buffer) => {
                        if self.on_read(&mut buffer, result?).await.is_break() {
                            break Ok(());
                        }
                    }

                    result = next_playing_message => {
                        if let Some((channel, packet)) = result {
                            let header = Self::get_interleaved_prefix(channel, packet.remaining().try_into().unwrap());

                            Self::write_all_vectored(
                                &mut self.write_half,
                                &mut [IoSlice::new(&header), IoSlice::new(&packet)],
                            ).await?;
                        } else {
                            self.state = State::Init;

                            break Ok(());
                        }
                    }
                }
            } else {
                tokio::select! {
                    biased;

                    () = self.node_context.cancel.cancelled() => {
                        break Ok(());
                    }

                    result = self.read_half.read_buf(&mut buffer) => {
                        if self.on_read(&mut buffer, result?).await.is_break() {
                            break Ok(());
                        }
                    }
                }
            }
        }
    }

    async fn on_read(&mut self, buffer: &mut BytesMut, bytes_read: usize) -> ControlFlow<()> {
        if bytes_read == 0 {
            if buffer.len() == buffer.capacity() {
                // Can't send a 413 in response here because we don't have the CSeq.

                debug!(
                    "Client sent a RTSP message larger than {} bytes",
                    Self::MAX_RECEIVING_MESSAGE_SIZE_BYTES
                );
            }

            return ControlFlow::Break(());
        }

        // TODO: Perhaps someday we could develop a more optimized parser.
        match rtsp_types::Message::<&[u8]>::parse(&&*buffer) {
            Ok((message, bytes_consumed)) => {
                if let Err(err) = self.handle_message(message).await {
                    warn!("RTSP Error: {err}");

                    return ControlFlow::Break(());
                }

                buffer.advance(bytes_consumed);
            }
            Err(rtsp_types::ParseError::Incomplete(_)) => {}
            Err(rtsp_types::ParseError::Error) => {
                debug!("Client sent a malformed RTSP message");

                return ControlFlow::Break(());
            }
        }

        ControlFlow::Continue(())
    }

    async fn handle_message(&mut self, message: rtsp_types::Message<&[u8]>) -> Result<(), Error> {
        match message {
            rtsp_types::Message::Request(request) => {
                debug!("Got RTSP message: {request:?}");

                // Whatev.
                let is_close = request
                    .header(&rtsp_types::headers::CONNECTION)
                    .is_some_and(|connection| connection.as_str().contains("close"));

                let node_context = self.node_context.clone();

                match RequestCtx::new(request, &node_context) {
                    Ok(request_ctx) => self.handle_request(request_ctx).await?,
                    Err(RequestCtxError::HeaderParseError(header_parse_error)) => {
                        return Err(Error::HeaderParse(header_parse_error))
                    }
                    Err(RequestCtxError::NoCSeq) => return Err(Error::InvalidRtspMessage),
                    Err(RequestCtxError::WellFormedInvalidRequest { response }) => {
                        self.send(response).await?;
                    }
                }

                if is_close {
                    return Err(Error::ConnectionClosed);
                }
            }
            rtsp_types::Message::Response(_) => return Err(Error::InvalidRtspMessage),

            // We ignore RTCP packets (and any other spurious data messages).
            rtsp_types::Message::Data(_) => {}
        }

        Ok(())
    }

    async fn handle_request(&mut self, request_ctx: RequestCtx<'_>) -> Result<(), Error> {
        if request_ctx
            .typed_header::<rtsp_types::headers::Session>()?
            .is_some()
        {
            self.send(ResponseBuilder::new(StatusCode::SessionNotFound).empty(request_ctx))
                .await?;

            return Ok(());
        }

        let route_request_ctx = request_ctx.clone();
        let response = match (request_ctx.method(), route(&route_request_ctx)) {
            (
                rtsp_types::Method::Announce
                | rtsp_types::Method::GetParameter
                | rtsp_types::Method::Pause
                | rtsp_types::Method::PlayNotify
                | rtsp_types::Method::Record
                | rtsp_types::Method::Redirect
                | rtsp_types::Method::SetParameter
                | rtsp_types::Method::Extension(_),
                route,
            ) => {
                drop(route);

                self.send(ResponseBuilder::new(StatusCode::NotImplemented).empty(request_ctx))
                    .await?;

                return Ok(());
            }

            (rtsp_types::Method::Options, Some(route)) => route.handle_options(request_ctx),
            (rtsp_types::Method::Setup, Some(route)) => {
                route.handle_setup(request_ctx, &mut self.state)?
            }
            (rtsp_types::Method::Describe, Some(route)) => {
                route.handle_describe(request_ctx, &mut self.state)?
            }
            (rtsp_types::Method::Play, Some(route)) => {
                route.handle_play(request_ctx, &mut self.state)?
            }
            (rtsp_types::Method::Teardown, Some(route)) => {
                route.handle_teardown(request_ctx, &mut self.state)?
            }

            (_, None) => {
                self.send(ResponseBuilder::new(StatusCode::NotFound).empty(request_ctx))
                    .await?;

                return Ok(());
            }
        };

        self.send(response).await?;

        Ok(())
    }

    async fn send<Body>(&mut self, response: rtsp_types::Response<Body>) -> Result<(), Error>
    where
        Body: AsRef<[u8]> + std::fmt::Debug,
    {
        debug!("Sending RTSP message: {response:?}");

        self.write_buffer.reserve(response.write_len().into_usize());

        let mut writer = (&mut self.write_buffer).writer();
        response
            .write(&mut writer)
            .unwrap_or_else(|_| unreachable!());

        self.write_half
            .write_all_buf(&mut self.write_buffer)
            .await?;

        self.write_buffer.clear();

        Ok(())
    }

    async fn write_all_vectored(
        mut output: impl AsyncWrite + Unpin,
        mut input: &mut [IoSlice<'_>],
    ) -> io::Result<()> {
        IoSlice::advance_slices(&mut input, 0);

        while !input.is_empty() {
            match output.write_vectored(input).await {
                Ok(0) => {
                    return Err(io::Error::from(io::ErrorKind::WriteZero));
                }
                Ok(n) => IoSlice::advance_slices(&mut input, n),
                Err(ref error) if matches!(error.kind(), io::ErrorKind::Interrupted) => {}
                Err(error) => return Err(error),
            }
        }

        Ok(())
    }

    const fn get_interleaved_prefix(channel: u8, payload_length: u16) -> [u8; 4] {
        let payload_length = payload_length.to_be_bytes();

        [b'\x24', channel, payload_length[0], payload_length[1]]
    }
}

// This approximates the RTSP spec's session behavior pretty well!
// But not perfectly, because tracks from one session could be played from multiple
// different connections in the system described by the spec.
#[derive(Debug, Default)]
#[allow(clippy::large_enum_variant)]
enum State {
    #[default]
    Init,

    Setup {
        stream_name: Arc<str>,
        viewer_count: ViewerCountAllocation,
        audio_channels: Option<Channels>,
        video_channels: Option<Channels>,
    },
    Playing {
        stream_name: Arc<str>,
        viewer_count: ViewerCountAllocation,
        video: Option<Sequence<VideoSequencePlayerAsRtpPackets>>,
        audio: Option<Sequence<AudioSequencePlayerAsRtpPackets>>,
    },
}

#[derive(Debug)]
struct Sequence<Player> {
    player: Player,
    packets: ArcIterator<RtpPacket>,
    rtcp: rtcp::Manager,
    channels: Channels,
}

impl<Player: Stream<Item = Arc<[RtpPacket]>> + Unpin> Stream for Sequence<Player> {
    type Item = (u8, Bytes);

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let mut this = self.as_mut();

        if let Poll::Ready(packet) = this.rtcp.poll_next_unpin(cx) {
            return Poll::Ready(Some((this.channels.rtcp_channel, packet.unwrap())));
        }

        loop {
            if let Some(packet) = this.packets.next() {
                this.rtcp.process_report(packet.report);

                return Poll::Ready(Some((this.channels.rtp_channel, packet.packet)));
            }

            let Some(packets) = ready!(this.player.poll_next_unpin(cx)) else {
                return Poll::Ready(None);
            };
            this.packets = ArcIterator::new(packets);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Channels {
    rtp_channel: u8,
    rtcp_channel: u8,
}

impl<Player> Sequence<Player> {
    fn bye(self) -> Option<(u8, Bytes)> {
        self.rtcp
            .bye()
            .map(|packet| (self.channels.rtcp_channel, packet))
    }
}

#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    HeaderParse(#[from] rtsp_types::headers::HeaderParseError),

    #[error("The client sent an RTSP message that was invalid but otherwise well-formed")]
    InvalidRtspMessage,

    #[error("The client requested that the connection be closed")]
    ConnectionClosed,

    #[error(transparent)]
    Io(#[from] io::Error),
}
