use std::{
    future::Future,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};

use bytes::Bytes;
use futures::ready;
use pin_project::pin_project;
use raibu_segmenter::{GetPartResult, TrackType};
use tokio::{
    sync::futures::OwnedNotified,
    time::{sleep, timeout, Sleep, Timeout},
};

use crate::streams::Streams;

use super::OnPlaylistUpdateStatus;

pub enum OnPlaylistUpdateResult {
    Ready(Bytes),
    OutOfRange,
    NotFound,
    Timeout,
}

#[pin_project]
pub struct OnPlaylistUpdate<'a> {
    #[pin]
    inner: OnPlaylistUpdateInner<'a>,
}

#[pin_project(project = OnPlaylistUpdateInnerProj)]
enum OnPlaylistUpdateInner<'a> {
    Waiting {
        #[pin]
        notified: OwnedNotified,

        #[pin]
        timeout: Sleep,

        stream_name: Arc<str>,
        streams: &'a Streams,
        track: TrackType,

        segment_sequence_number: u64,
        part: Option<u64>,
    },
    Existing(Option<Bytes>),
    NotFound,
    OutOfBounds,
}

impl<'a> OnPlaylistUpdate<'a> {
    pub(super) fn new_waiting(
        notified: OwnedNotified,
        stream_name: Arc<str>,
        streams: &'a Streams,
        track: TrackType,
        segment_sequence_number: u64,
        part: Option<u64>,
    ) -> Self {
        Self {
            inner: OnPlaylistUpdateInner::Waiting {
                notified,
                timeout: sleep(Duration::from_millis(2000 * 3)),
                stream_name,
                streams,
                track,
                segment_sequence_number,
                part,
            },
        }
    }

    pub(super) const fn new_existing(playlist: Bytes) -> Self {
        Self {
            inner: OnPlaylistUpdateInner::Existing(Some(playlist)),
        }
    }

    pub(super) const fn new_not_found() -> Self {
        Self {
            inner: OnPlaylistUpdateInner::NotFound,
        }
    }

    pub(super) const fn new_out_of_bounds() -> Self {
        Self {
            inner: OnPlaylistUpdateInner::OutOfBounds,
        }
    }
}

impl Future for OnPlaylistUpdate<'_> {
    type Output = OnPlaylistUpdateResult;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.as_mut().project();

        Poll::Ready(match this.inner.project() {
            OnPlaylistUpdateInnerProj::Waiting {
                mut notified,
                timeout,
                stream_name,
                streams,
                track,
                segment_sequence_number,
                part,
            } => {
                if timeout.poll(cx).is_ready() {
                    OnPlaylistUpdateResult::Timeout
                } else {
                    ready!(notified.as_mut().poll(cx));

                    let Some(stream) = streams.get_stream(stream_name) else {
                        return Poll::Ready(OnPlaylistUpdateResult::NotFound);
                    };

                    let result = match track {
                        TrackType::Video => {
                            let rendition_report = stream.audio.read().take_rendition_report();
                            stream.video.read().get_on_hls_playlist_update(
                                *segment_sequence_number,
                                *part,
                                &rendition_report,
                            )
                        }
                        TrackType::Audio => {
                            let rendition_report = stream.video.read().take_rendition_report();
                            stream.audio.read().get_on_hls_playlist_update(
                                *segment_sequence_number,
                                *part,
                                &rendition_report,
                            )
                        }
                    };

                    match result {
                        OnPlaylistUpdateStatus::Existing(playlist) => {
                            OnPlaylistUpdateResult::Ready(playlist)
                        }
                        OnPlaylistUpdateStatus::Wait(new_notified) => {
                            notified.set(new_notified);

                            return self.poll(cx);
                        }
                        OnPlaylistUpdateStatus::OutOfBounds => OnPlaylistUpdateResult::OutOfRange,
                        OnPlaylistUpdateStatus::ExistingGap => OnPlaylistUpdateResult::NotFound,
                    }
                }
            }
            OnPlaylistUpdateInnerProj::Existing(bytes) => OnPlaylistUpdateResult::Ready(
                bytes
                    .take()
                    .expect("OnPlaylistUpdate to not be polled after finishing"),
            ),
            OnPlaylistUpdateInnerProj::NotFound => OnPlaylistUpdateResult::NotFound,
            OnPlaylistUpdateInnerProj::OutOfBounds => OnPlaylistUpdateResult::OutOfRange,
        })
    }
}

#[pin_project]
pub struct OnPartReady<'a> {
    #[pin]
    inner: OnPartReadyInner<'a>,
}

impl<'a> OnPartReady<'a> {
    pub(super) fn new_waiting(
        notified: OwnedNotified,
        stream_name: Arc<str>,
        streams: &'a Streams,
        track: TrackType,
        segment_sequence_number: u64,
        part: u64,
    ) -> Self {
        Self {
            inner: OnPartReadyInner::Waiting {
                notified: timeout(Duration::from_millis(450), notified),
                stream_name,
                streams,
                track,
                segment_sequence_number,
                part,
            },
        }
    }

    pub(super) const fn new_existing(part: Bytes) -> Self {
        Self {
            inner: OnPartReadyInner::Existing(Some(part)),
        }
    }

    pub(super) const fn new_not_found() -> Self {
        Self {
            inner: OnPartReadyInner::NotFound,
        }
    }
}

#[pin_project(project = OnPartReadyInnerProj)]
enum OnPartReadyInner<'a> {
    Waiting {
        #[pin]
        notified: Timeout<OwnedNotified>,

        stream_name: Arc<str>,
        streams: &'a Streams,
        track: TrackType,

        segment_sequence_number: u64,
        part: u64,
    },
    Existing(Option<Bytes>),
    NotFound,
}

impl Future for OnPartReady<'_> {
    type Output = OnPartReadyResult;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.project();

        Poll::Ready(match this.inner.project() {
            OnPartReadyInnerProj::Waiting {
                notified,
                stream_name,
                streams,
                track,
                segment_sequence_number,
                part,
            } => match ready!(notified.poll(cx)) {
                Ok(()) => {
                    let Some(stream) = streams.get_stream(stream_name) else {
                        return Poll::Ready(OnPartReadyResult::NotFound);
                    };

                    let result = match track {
                        TrackType::Video => stream
                            .video
                            .read()
                            .get_part(*segment_sequence_number, *part),
                        TrackType::Audio => stream
                            .audio
                            .read()
                            .get_part(*segment_sequence_number, *part),
                    };

                    if let Some(GetPartResult::Existing(part)) = result {
                        OnPartReadyResult::Ready(part)
                    } else {
                        OnPartReadyResult::NotFound
                    }
                }
                Err(_) => OnPartReadyResult::Timeout,
            },
            OnPartReadyInnerProj::Existing(bytes) => OnPartReadyResult::Ready(
                bytes
                    .take()
                    .expect("OnPartReady to not be polled after finishing"),
            ),
            OnPartReadyInnerProj::NotFound => OnPartReadyResult::NotFound,
        })
    }
}

pub enum OnPartReadyResult {
    Ready(Bytes),
    NotFound,
    Timeout,
}
