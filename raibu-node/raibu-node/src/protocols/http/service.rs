use std::{
    convert::Infallible,
    pin::Pin,
    task::{Context, Poll},
};

use bytes::{Buf, Bytes};
use hyper::{
    body::{Body, Frame, Incoming, SizeHint},
    Method, Request, Response,
};
use percent_encoding::percent_decode_str;
use raibu_segmenter::TrackType;
use raibu_shared::arc_iterator::BytesList;
use tracing::debug;

use crate::{
    protocols::NodeContext,
    streams::{
        track_description::{OnPartReadyResult, OnPlaylistUpdateResult},
        StreamRef,
    },
};

// TODO: We don't track viewer counts in HLS yet. What we'll probably do is:
// * generate a node-local session when someone requests the master.m3u8
// * the master.m3u8 will present media playlist urls and segment urls with
//   the session id in the path
// * sessions expire after some amount of inactivity
// * keep a maximum number sessions for a stream, based off of the max viewer
//   count
// * the sessions will track their playback rate
// * if the number of sessions is maxed out for the stream and a new session
//   is requested, then kick out the session with the lowest playback rate,
//   if below a constant like 0.5
// * if there are no sessions below that constant, deny service
pub async fn segmented_service(
    request: Request<Incoming>,
    node_context: NodeContext,
) -> Result<Response<ResponseBody>, Infallible> {
    debug!(
        "Request: {} {}",
        request.method(),
        request
            .uri()
            .path_and_query()
            .map_or_else(|| request.uri().path(), |pq| pq.as_str())
    );

    let Some(mut path_segments) = request.uri().path().strip_prefix("/").map(|path| {
        path.split('/')
            .map(|segment| percent_decode_str(segment).decode_utf8_lossy())
    }) else {
        return Ok(not_found());
    };

    let stream_key = path_segments.next();
    let Some(stream_key) = stream_key.as_deref() else {
        return Ok(not_found());
    };

    // TODO: Can we cache this description for the connection?
    let Some(stream) = node_context.streams.get_stream(stream_key) else {
        return Ok(not_found());
    };

    let response = match path_segments.next().as_deref() {
        // TODO: If we supported DASH, we would put it here
        // Some("playlist.mpd") => {
        //     if path_segments.next().is_some() {
        //         return Ok(not_found());
        //     }

        //     get_dash_playlist(&request, &stream, &node_context)
        // }
        Some("master.m3u8") => {
            if path_segments.next().is_some() {
                return Ok(not_found());
            }

            get_master_hls_playlist(&request, &stream)
        }
        Some("video.m3u8") => {
            if path_segments.next().is_some() {
                return Ok(not_found());
            }

            get_track_hls_playlist(&request, stream, TrackType::Video, &node_context).await
        }
        Some("audio.m3u8") => {
            if path_segments.next().is_some() {
                return Ok(not_found());
            }

            get_track_hls_playlist(&request, stream, TrackType::Audio, &node_context).await
        }
        Some("video") => {
            let Some(file_name) = path_segments.next() else {
                return Ok(not_found());
            };
            if path_segments.next().is_some() {
                return Ok(not_found());
            }

            get_file(
                &node_context,
                &request,
                stream,
                &file_name,
                TrackType::Video,
            )
            .await
        }
        Some("audio") => {
            let Some(file_name) = path_segments.next() else {
                return Ok(not_found());
            };
            if path_segments.next().is_some() {
                return Ok(not_found());
            }

            get_file(
                &node_context,
                &request,
                stream,
                &file_name,
                TrackType::Audio,
            )
            .await
        }
        _ => return Ok(not_found()),
    };

    Ok(response)
}

fn get_master_hls_playlist(
    request: &Request<Incoming>,
    stream: &StreamRef<'_>,
) -> Response<ResponseBody> {
    if !matches!(request.method(), &Method::GET) {
        return Response::builder()
            .status(501)
            .header("Access-Control-Allow-Origin", "*")
            .body(ResponseBody::empty())
            .unwrap();
    }

    Response::builder()
        .status(200)
        .header("Access-Control-Allow-Origin", "*")
        .header("Content-Type", "application/vnd.apple.mpegurl")
        .header("Content-Encoding", "gzip")
        .body(ResponseBody::bytes(stream.master_hls_playlist.clone()))
        .unwrap()
}

async fn get_track_hls_playlist(
    request: &Request<Incoming>,
    stream: StreamRef<'_>,
    track: TrackType,
    ctx: &NodeContext,
) -> Response<ResponseBody> {
    if !matches!(request.method(), &Method::GET) {
        return Response::builder()
            .status(501)
            .header("Access-Control-Allow-Origin", "*")
            .body(ResponseBody::empty())
            .unwrap();
    }

    let directives = Directives::parse(request);

    match directives {
        Directives {
            media_segment_number: None,
            part_index: None,
        } => {
            let playlist = match track {
                TrackType::Video => {
                    let rendition_report = stream.audio.read().take_rendition_report();
                    stream.video.read().get_hls_playlist(rendition_report)
                }
                TrackType::Audio => {
                    let rendition_report = stream.video.read().take_rendition_report();
                    stream.audio.read().get_hls_playlist(rendition_report)
                }
            };

            Response::builder()
                .status(200)
                .header("Access-Control-Allow-Origin", "*")
                .header("Content-Type", "application/vnd.apple.mpegurl")
                .header("Content-Encoding", "gzip")
                .body(ResponseBody::bytes(playlist))
                .unwrap()
        }
        Directives {
            media_segment_number: Some(media_segment_number),
            part_index,
        } => {
            let result = match track {
                TrackType::Video => {
                    let rendition_report = stream.audio.read().take_rendition_report();
                    let fut = stream.video.read().on_hls_track_playlist_update(
                        ctx,
                        stream.get_public_key(),
                        &rendition_report,
                        media_segment_number,
                        part_index,
                    );
                    fut.await
                }
                TrackType::Audio => {
                    let rendition_report = stream.video.read().take_rendition_report();
                    let fut = stream.audio.read().on_hls_track_playlist_update(
                        ctx,
                        stream.get_public_key(),
                        &rendition_report,
                        media_segment_number,
                        part_index,
                    );
                    fut.await
                }
            };

            match result {
                OnPlaylistUpdateResult::Ready(playlist) => Response::builder()
                    .status(200)
                    .header("Access-Control-Allow-Origin", "*")
                    .header("Content-Type", "application/vnd.apple.mpegurl")
                    .header("Content-Encoding", "gzip")
                    .body(ResponseBody::bytes(playlist))
                    .unwrap(),
                OnPlaylistUpdateResult::NotFound => Response::builder()
                    .status(404)
                    .header("Access-Control-Allow-Origin", "*")
                    .body(ResponseBody::empty())
                    .unwrap(),
                OnPlaylistUpdateResult::OutOfRange => Response::builder()
                    .status(400)
                    .header("Access-Control-Allow-Origin", "*")
                    .body(ResponseBody::empty())
                    .unwrap(),
                OnPlaylistUpdateResult::Timeout => Response::builder()
                    .status(503)
                    .header("Access-Control-Allow-Origin", "*")
                    .body(ResponseBody::empty())
                    .unwrap(),
            }
        }
        Directives {
            media_segment_number: None,
            part_index: Some(_),
        } => Response::builder()
            .status(400)
            .header("Access-Control-Allow-Origin", "*")
            .body(ResponseBody::empty())
            .unwrap(),
    }
}

async fn get_file(
    node_context: &NodeContext,
    request: &Request<Incoming>,
    stream: StreamRef<'_>,
    file_name: &str,
    track: TrackType,
) -> Response<ResponseBody> {
    if !matches!(request.method(), &Method::GET) {
        return Response::builder()
            .status(501)
            .header("Access-Control-Allow-Origin", "*")
            .body(ResponseBody::empty())
            .unwrap();
    }

    let mut segments = file_name.split('.');

    let Some(sequence_number) = segments
        .next()
        .and_then(|segment| segment.parse::<u64>().ok())
    else {
        return not_found();
    };

    let route = match segments.next() {
        Some("map") => {
            if let Ok(map_index) = sequence_number.try_into() {
                if !matches!(segments.next(), Some("mp4")) {
                    return not_found();
                }

                FileRoute::Map { index: map_index }
            } else {
                return not_found();
            }
        }
        Some("m4s") => FileRoute::Segment {
            segment_sequence_number: sequence_number,
        },
        Some(part_index) => {
            let Ok(part_index) = part_index.parse::<u64>() else {
                return not_found();
            };

            if !matches!(segments.next(), Some("m4s")) {
                return not_found();
            }

            FileRoute::Part {
                segment_sequence_number: sequence_number,
                part: part_index,
            }
        }

        _ => return not_found(),
    };

    if segments.next().is_some() {
        return not_found();
    }

    match route {
        FileRoute::Segment {
            segment_sequence_number,
        } => match track {
            TrackType::Video => stream.video.read().get_segment(segment_sequence_number),
            TrackType::Audio => stream.audio.read().get_segment(segment_sequence_number),
        }
        .map_or_else(not_found, |segment| {
            Response::builder()
                .status(200)
                .header("Access-Control-Allow-Origin", "*")
                .header("Content-Type", "video/iso.segment")
                .body(ResponseBody::bytes_list(segment))
                .unwrap()
        }),
        FileRoute::Part {
            segment_sequence_number,
            part,
        } => {
            let result = match track {
                TrackType::Video => {
                    let fut = stream.video.read().on_part_ready(
                        node_context,
                        stream.get_public_key().clone(),
                        segment_sequence_number,
                        part,
                    );
                    fut.await
                }
                TrackType::Audio => {
                    let fut = stream.audio.read().on_part_ready(
                        node_context,
                        stream.get_public_key().clone(),
                        segment_sequence_number,
                        part,
                    );
                    fut.await
                }
            };

            match result {
                OnPartReadyResult::Ready(part) => Response::builder()
                    .status(200)
                    .header("Access-Control-Allow-Origin", "*")
                    .header("Content-Type", "video/iso.segment")
                    .body(ResponseBody::bytes(part))
                    .unwrap(),
                OnPartReadyResult::NotFound => not_found(),
                OnPartReadyResult::Timeout => Response::builder()
                    .status(503)
                    .header("Access-Control-Allow-Origin", "*")
                    .header("Content-Type", "video/iso.segment")
                    .body(ResponseBody::empty())
                    .unwrap(),
            }
        }
        FileRoute::Map { index } => match track {
            TrackType::Video => stream.video.read().get_initialization_segment(index),
            TrackType::Audio => stream.audio.read().get_initialization_segment(index),
        }
        .map_or_else(not_found, |map| {
            Response::builder()
                .status(200)
                .header("Access-Control-Allow-Origin", "*")
                .header("Content-Type", "video/mp4")
                .body(ResponseBody::bytes(map))
                .unwrap()
        }),
    }
}
enum FileRoute {
    Segment {
        segment_sequence_number: u64,
    },
    Part {
        segment_sequence_number: u64,
        part: u64,
    },
    Map {
        index: u32,
    },
}

fn not_found() -> Response<ResponseBody> {
    Response::builder()
        .status(404)
        .header("Access-Control-Allow-Origin", "*")
        .body(ResponseBody::empty())
        .unwrap()
}

#[derive(Default)]
struct Directives {
    media_segment_number: Option<u64>,
    part_index: Option<u64>,
}

impl Directives {
    fn parse(request: &Request<Incoming>) -> Self {
        let mut directives = Self::default();

        let query = request
            .uri()
            .query()
            .map(|query| form_urlencoded::parse(query.as_bytes()))
            .into_iter()
            .flatten();
        for (key, value) in query {
            match &*key {
                "_HLS_msn" => {
                    if let Ok(msn) = (*value).parse() {
                        directives.media_segment_number = Some(msn);
                    }
                }
                "_HLS_part" => {
                    if let Ok(part) = (*value).parse() {
                        directives.part_index = Some(part);
                    }
                }
                _ => {}
            }
        }

        directives
    }
}

#[derive(Debug)]
pub enum ResponseBody {
    Empty,
    Bytes(Option<Bytes>),
    BytesList(BytesList),
}

impl ResponseBody {
    pub const fn empty() -> Self {
        Self::Empty
    }

    pub const fn bytes(bytes: Bytes) -> Self {
        Self::Bytes(Some(bytes))
    }

    pub const fn bytes_list(bytes_list: BytesList) -> Self {
        Self::BytesList(bytes_list)
    }
}

impl Body for ResponseBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        Poll::Ready(match self.get_mut() {
            Self::Empty => None,
            Self::Bytes(bytes) => bytes.take().map(|bytes| Ok(Frame::data(bytes))),
            Self::BytesList(bytes_list) => {
                bytes_list.next_bytes().map(|bytes| Ok(Frame::data(bytes)))
            }
        })
    }

    fn is_end_stream(&self) -> bool {
        match self {
            Self::Empty => true,
            Self::Bytes(bytes) => bytes.is_none(),
            Self::BytesList(bytes_list) => !bytes_list.has_remaining(),
        }
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Self::Empty => SizeHint::with_exact(0),
            Self::Bytes(bytes) => bytes.as_ref().map_or_else(
                || SizeHint::with_exact(0),
                |bytes| SizeHint::with_exact(bytes.remaining() as u64),
            ),
            Self::BytesList(bytes_list) => SizeHint::with_exact(bytes_list.remaining() as u64),
        }
    }
}
