use std::mem;

use percent_encoding::percent_decode_str;
use raibu_rtp::rtcp;
use raibu_shared::arc_iterator::ArcIterator;
use rtsp_types::{
    headers::{RtpLowerTransport, RtpProfile, RtpTransport, RtpTransportParameters, Transport},
    Response, StatusCode,
};

use crate::{
    protocols::{rtsp::connection::Sequence, NodeContext},
    streams::StreamRef,
};

use super::{Channels, RequestCtx, ResponseBuilder};

pub fn route<'a>(request_ctx: &'a RequestCtx) -> Option<Route<'a>> {
    let path = request_ctx
        .request_uri()
        .and_then(rtsp_types::Url::path_segments)
        .map(Iterator::collect::<Vec<_>>);

    match path.as_deref() {
        None => Some(Route::Glob(Route::GLOB)),
        Some([stream_name]) => Some(Route::Stream(Route::stream(get_description(
            stream_name,
            request_ctx.get_node_context(),
        )?))),
        Some([stream_name, "video"]) => Some(Route::Track(Route::track(
            get_description(stream_name, request_ctx.get_node_context())?,
            TrackType::Video,
        ))),
        Some([stream_name, "audio"]) => Some(Route::Track(Route::track(
            get_description(stream_name, request_ctx.get_node_context())?,
            TrackType::Audio,
        ))),
        _ => None,
    }
}

fn get_description<'a>(stream_name: &str, node_context: &'a NodeContext) -> Option<StreamRef<'a>> {
    let decoded = percent_decode_str(stream_name).decode_utf8().ok()?;

    node_context.streams.get_stream(&decoded)
}

type MethodHandler<'a, State> = &'a (dyn Fn(RequestCtx, &mut super::State, State) -> Result<Response<String>, super::Error>
         + Sync);

struct RouteHandler<'a, State> {
    describe: Option<MethodHandler<'a, State>>,
    teardown: Option<MethodHandler<'a, State>>,
    setup: Option<MethodHandler<'a, State>>,
    play: Option<MethodHandler<'a, State>>,
    state: State,
}

impl<State> RouteHandler<'_, State> {
    pub fn handle_options(self, request_ctx: RequestCtx) -> Response<String> {
        let mut response = ResponseBuilder::new(StatusCode::Ok);

        {
            let mut allowed = Vec::with_capacity(5);

            if self.describe.is_some() {
                allowed.push(rtsp_types::Method::Describe);
            }
            if self.teardown.is_some() {
                allowed.push(rtsp_types::Method::Teardown);
            }
            if self.setup.is_some() {
                allowed.push(rtsp_types::Method::Setup);
            }
            if self.play.is_some() {
                allowed.push(rtsp_types::Method::Play);
            }
            if !allowed.is_empty() {
                allowed.push(rtsp_types::Method::Options);
            }

            if !allowed.is_empty() {
                response = response.typed_header(&rtsp_types::headers::Allow::from(allowed));
            }
        }

        response = response.typed_header(&rtsp_types::headers::Public::from(vec![
            rtsp_types::Method::Options,
            rtsp_types::Method::Describe,
            rtsp_types::Method::Teardown,
            rtsp_types::Method::Setup,
            rtsp_types::Method::Play,
        ]));

        response.empty(request_ctx)
    }

    pub fn handle_describe(
        self,
        request_ctx: RequestCtx,
        state: &mut super::State,
    ) -> Result<Response<String>, super::Error> {
        if let Some(describe) = self.describe {
            describe(request_ctx, state, self.state)
        } else {
            Ok(ResponseBuilder::new(StatusCode::MethodNotAllowed).empty(request_ctx))
        }
    }

    pub fn handle_teardown(
        self,
        request_ctx: RequestCtx,
        state: &mut super::State,
    ) -> Result<Response<String>, super::Error> {
        if let Some(teardown) = self.teardown {
            teardown(request_ctx, state, self.state)
        } else {
            Ok(ResponseBuilder::new(StatusCode::MethodNotAllowed).empty(request_ctx))
        }
    }

    pub fn handle_setup(
        self,
        request_ctx: RequestCtx,
        state: &mut super::State,
    ) -> Result<Response<String>, super::Error> {
        if let Some(setup) = self.setup {
            setup(request_ctx, state, self.state)
        } else {
            Ok(ResponseBuilder::new(StatusCode::MethodNotAllowed).empty(request_ctx))
        }
    }

    pub fn handle_play(
        self,
        request_ctx: RequestCtx,
        state: &mut super::State,
    ) -> Result<Response<String>, super::Error> {
        if let Some(play) = self.play {
            play(request_ctx, state, self.state)
        } else {
            Ok(ResponseBuilder::new(StatusCode::MethodNotAllowed).empty(request_ctx))
        }
    }
}

#[allow(private_interfaces)]
pub enum Route<'a> {
    Glob(RouteHandler<'a, ()>),
    Stream(RouteHandler<'a, StreamRef<'a>>),
    Track(RouteHandler<'a, (StreamRef<'a>, TrackType)>),
}

impl<'a> Route<'a> {
    pub fn handle_options(self, request_ctx: RequestCtx) -> Response<String> {
        match self {
            Self::Glob(route) => route.handle_options(request_ctx),
            Self::Stream(route) => route.handle_options(request_ctx),
            Self::Track(route) => route.handle_options(request_ctx),
        }
    }

    pub fn handle_describe(
        self,
        request_ctx: RequestCtx,
        state: &mut super::State,
    ) -> Result<Response<String>, super::Error> {
        match self {
            Self::Glob(route) => route.handle_describe(request_ctx, state),
            Self::Stream(route) => route.handle_describe(request_ctx, state),
            Self::Track(route) => route.handle_describe(request_ctx, state),
        }
    }

    pub fn handle_teardown(
        self,
        request_ctx: RequestCtx,
        state: &mut super::State,
    ) -> Result<Response<String>, super::Error> {
        match self {
            Self::Glob(route) => route.handle_teardown(request_ctx, state),
            Self::Stream(route) => route.handle_teardown(request_ctx, state),
            Self::Track(route) => route.handle_teardown(request_ctx, state),
        }
    }

    pub fn handle_setup(
        self,
        request_ctx: RequestCtx,
        state: &mut super::State,
    ) -> Result<Response<String>, super::Error> {
        match self {
            Self::Glob(route) => route.handle_setup(request_ctx, state),
            Self::Stream(route) => route.handle_setup(request_ctx, state),
            Self::Track(route) => route.handle_setup(request_ctx, state),
        }
    }

    pub fn handle_play(
        self,
        request_ctx: RequestCtx,
        state: &mut super::State,
    ) -> Result<Response<String>, super::Error> {
        match self {
            Self::Glob(route) => route.handle_play(request_ctx, state),
            Self::Stream(route) => route.handle_play(request_ctx, state),
            Self::Track(route) => route.handle_play(request_ctx, state),
        }
    }

    const GLOB: RouteHandler<'static, ()> = RouteHandler {
        describe: None,
        teardown: None,
        setup: None,
        play: None,
        state: (),
    };

    fn stream(stream: StreamRef<'a>) -> RouteHandler<'a, StreamRef<'a>> {
        RouteHandler {
            describe: Some(&|request_ctx, _, stream| {
                if let Some(accept) = request_ctx.typed_header::<rtsp_types::headers::Accept>()? {
                    let is_acceptable = accept.iter().any(|media_type| {
                        media_type.type_.is_none()
                            || (matches!(
                                media_type.type_,
                                Some(rtsp_types::headers::accept::MediaType::Application)
                            ) && matches!(media_type.subtype.as_deref(), None | Some("sdp")))
                    });

                    if !is_acceptable {
                        return Ok(
                            ResponseBuilder::new(StatusCode::NotAcceptable).empty(request_ctx)
                        );
                    }
                }

                Ok(ResponseBuilder::new(StatusCode::Ok)
                    .typed_header(&rtsp_types::headers::ContentType {
                        media_type: rtsp_types::headers::MediaType::Application,
                        media_subtype: "sdp".into(),
                        params: Vec::new(),
                    })
                    .build(request_ctx, stream.as_sdp().to_string()))
            }),

            teardown: Some(&|request_ctx, state, stream| match &state {
                super::State::Setup { stream_name, .. }
                | super::State::Playing { stream_name, .. }
                    if *stream_name == *stream.get_public_key() =>
                {
                    *state = super::State::Init;

                    Ok(ResponseBuilder::new(StatusCode::Ok).empty(request_ctx))
                }
                _ => {
                    Ok(ResponseBuilder::new(StatusCode::MethodNotValidInThisState)
                        .empty(request_ctx))
                }
            }),

            setup: Some(&|request_ctx, _, _| {
                Ok(
                    ResponseBuilder::new(StatusCode::AggregateOperationNotAllowed)
                        .empty(request_ctx),
                )
            }),

            play: Some(&move |request_ctx, state, stream| {
                let current_state = mem::take(state);
                match current_state {
                    super::State::Setup {
                        stream_name,
                        viewer_count,
                        audio_channels: Some(audio_channels),
                        video_channels: Some(video_channels),
                    }
                    | super::State::Playing {
                        stream_name,
                        viewer_count,
                        video:
                            Some(Sequence {
                                channels: video_channels,
                                ..
                            }),
                        audio:
                            Some(Sequence {
                                channels: audio_channels,
                                ..
                            }),
                    } if stream_name == *stream.get_public_key() => {
                        let domain = request_ctx.get_node_context().node_domain.borrow().clone();

                        *state = super::State::Playing {
                            stream_name,
                            viewer_count,
                            video: Some(Sequence {
                                player: stream.video.read().play().into(),
                                packets: ArcIterator::empty(),
                                rtcp: rtcp::Manager::new(domain.clone()),
                                channels: video_channels,
                            }),
                            audio: Some(Sequence {
                                player: stream.audio.read().play().into(),
                                packets: ArcIterator::empty(),
                                rtcp: rtcp::Manager::new(domain),
                                channels: audio_channels,
                            }),
                        }
                    }
                    _ => {
                        *state = current_state;

                        return Ok(ResponseBuilder::new(StatusCode::MethodNotValidInThisState)
                            .empty(request_ctx));
                    }
                }

                Ok(ResponseBuilder::new(StatusCode::Ok).empty(request_ctx))
            }),

            state: stream,
        }
    }

    fn track(
        stream: StreamRef<'_>,
        track_type: TrackType,
    ) -> RouteHandler<'_, (StreamRef<'_>, TrackType)> {
        RouteHandler {
            describe: None,

            teardown: Some(&|request_ctx, _, _| {
                Ok(
                    ResponseBuilder::new(StatusCode::OnlyAggregateOperationAllowed)
                        .empty(request_ctx),
                )
            }),

            setup: Some(&|request_ctx, state, (stream, track_type)| {
                let Some(transports_header) =
                    request_ctx.typed_header::<rtsp_types::headers::Transports>()?
                else {
                    return Ok(ResponseBuilder::new(StatusCode::BadRequest).empty(request_ctx));
                };

                if transports_header
                    .iter()
                    .all(|transport| !is_transport_acceptable(transport))
                {
                    return Ok(
                        ResponseBuilder::new(StatusCode::UnsupportedTransport).empty(request_ctx)
                    );
                }

                match state {
                    super::State::Init => {
                        let Some(viewer_count) = stream.viewer_count.try_get_allocation() else {
                            return Ok(ResponseBuilder::new(StatusCode::ServiceUnavailable)
                                .empty(request_ctx));
                        };

                        *state = match track_type {
                            TrackType::Video => super::State::Setup {
                                stream_name: stream.get_public_key().clone(),
                                viewer_count,
                                audio_channels: None,
                                video_channels: Some(Channels::from(track_type)),
                            },
                            TrackType::Audio => super::State::Setup {
                                stream_name: stream.get_public_key().clone(),
                                viewer_count,
                                audio_channels: Some(Channels::from(track_type)),
                                video_channels: None,
                            },
                        };
                    }
                    super::State::Setup {
                        stream_name,
                        audio_channels,
                        video_channels,
                        ..
                    } => {
                        if *stream.get_public_key() != *stream_name {
                            return Ok(ResponseBuilder::new(StatusCode::NotEnoughBandwidth)
                                .empty(request_ctx));
                        }

                        match track_type {
                            TrackType::Audio => *audio_channels = Some(Channels::from(track_type)),
                            TrackType::Video => *video_channels = Some(Channels::from(track_type)),
                        }
                    }
                    super::State::Playing { .. } => {
                        return Ok(ResponseBuilder::new(StatusCode::MethodNotValidInThisState)
                            .empty(request_ctx));
                    }
                }

                let channels = Channels::from(track_type);
                Ok(ResponseBuilder::new(StatusCode::Ok)
                    .typed_header(&rtsp_types::headers::Transports::from(vec![
                        Transport::Rtp(RtpTransport {
                            profile: RtpProfile::Avp,
                            lower_transport: Some(RtpLowerTransport::Tcp),
                            params: RtpTransportParameters {
                                unicast: true,
                                interleaved: Some((
                                    channels.rtp_channel,
                                    Some(channels.rtcp_channel),
                                )),
                                ..Default::default()
                            },
                        }),
                    ]))
                    .empty(request_ctx))
            }),

            play: Some(&|request_ctx, _, _| {
                Ok(
                    ResponseBuilder::new(StatusCode::OnlyAggregateOperationAllowed)
                        .empty(request_ctx),
                )
            }),

            state: (stream, track_type),
        }
    }
}

const fn is_transport_acceptable(transport: &Transport) -> bool {
    matches!(
        transport,
        Transport::Rtp(RtpTransport {
            profile: RtpProfile::Avp,
            lower_transport: Some(RtpLowerTransport::Tcp),
            params: RtpTransportParameters {
                unicast: true,
                multicast: false,
                interleaved: Some((_, Some(_))),
                ttl: None,
                rtcp_mux: false,
                append: false,
                port: None,
                client_port: None,
                server_port: None,
                destination: None,
                source: None,
                ..
            }
        })
    )
}

#[derive(Debug, Clone, Copy)]
enum TrackType {
    Video,
    Audio,
}

impl From<TrackType> for Channels {
    fn from(track_type: TrackType) -> Self {
        match track_type {
            TrackType::Video => Self {
                rtp_channel: 0,
                rtcp_channel: 1,
            },
            TrackType::Audio => Self {
                rtp_channel: 2,
                rtcp_channel: 3,
            },
        }
    }
}
