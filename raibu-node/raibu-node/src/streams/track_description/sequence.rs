use futures::{Stream, StreamExt, ready};
use pin_project::pin_project;
use raibu_rtp::codecs::RtpPacket;
use raibu_shared::codecs::{self, Configuration, Sample};
use std::{
    fmt::Debug,
    ops::{Deref, DerefMut},
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};
use tokio::sync::broadcast;
use tokio_stream::wrappers::{BroadcastStream, errors::BroadcastStreamRecvError};

#[derive(Debug, Clone)]
pub struct Sequence<C: codecs::Configuration> {
    configuration: C,

    // TODO: It might be worth considering creating our own sort of data structure
    // here for buffering and broadcasting samples because:
    //
    // 1. It'd be nice to limit the buffer based on the sum of the duration
    //    of samples, instead total number of samples like this channel.
    // 2. We could use it to keep the segmenter buffer as well, which would
    //    keep less allocations around, and wrap everything together in a very
    //    very nice bow.
    // 3. Being able to peak forward into samples further into the future
    //    than where the real-time player's play head is could open up some
    //    some more optimizations for smartly dropping samples.
    channel: broadcast::Sender<SequenceSample<C>>,
}

#[derive(Debug, Clone)]
pub struct SequenceSample<C: codecs::Configuration> {
    pub sample: C::Sample,
    pub rtp_packets: Arc<[RtpPacket]>,
}

impl<C: Configuration + 'static> Sequence<C> {
    // TODO: This implies we'll only ever buffer 50 samples, which is unlikely to
    // be enough.
    const CHANNEL_CAPACITY: usize = 50;

    pub(in crate::streams) fn new(configuration: C) -> Self {
        let (tx, _) = broadcast::channel(Self::CHANNEL_CAPACITY);

        Self {
            configuration,
            channel: tx,
        }
    }

    #[allow(clippy::needless_pass_by_ref_mut)]
    pub(in crate::streams) fn write(&mut self, sample: SequenceSample<C>) {
        self.channel.send(sample).ok();
    }

    pub const fn get_configuration(&self) -> &C {
        &self.configuration
    }
}

impl<C: Configuration + 'static> PartialEq for Sequence<C> {
    fn eq(&self, other: &Self) -> bool {
        other.channel.same_channel(&self.channel)
    }
}

impl<C: codecs::Configuration + PlayableCodec> Sequence<C> {
    pub fn play(&self) -> <C as PlayableCodec>::Player<'_> {
        <C as PlayableCodec>::Player::from(self)
    }
}

// TODO: We could develop more sophisticated methods of dropping samples
// when our spot in the buffer starts to back up, like dropping samples
// that would be presented to the client far too late in time, or
// codec-specific concepts of dropping samples that are less important
// or depend on other samples that we haven't sent.
pub trait PlayableCodec: codecs::Configuration + 'static {
    type Player<'a>: Stream<Item = SequenceSample<Self>> + From<&'a Sequence<Self>> + Debug;
}

impl PlayableCodec for codecs::av1::Configuration {
    type Player<'a> = SimpleSequencePlayer<Self>;
}

impl PlayableCodec for codecs::avc::Configuration {
    type Player<'a> = AvcSequencePlayer;
}

impl PlayableCodec for codecs::aac::Configuration {
    type Player<'a> = SimpleSequencePlayer<Self>;
}

impl PlayableCodec for codecs::opus::Configuration {
    type Player<'a> = SimpleSequencePlayer<Self>;
}

#[derive(Debug)]
pub enum VideoSequencePlayer {
    Av1(<codecs::av1::Configuration as PlayableCodec>::Player<'static>),
    Avc(<codecs::avc::Configuration as PlayableCodec>::Player<'static>),
}

#[derive(Debug)]
pub enum AudioSequencePlayer {
    Aac(<codecs::aac::Configuration as PlayableCodec>::Player<'static>),
    Opus(<codecs::opus::Configuration as PlayableCodec>::Player<'static>),
}

impl VideoSequencePlayer {
    pub fn get_video_configuration(&self) -> &dyn codecs::VideoConfiguration {
        match self {
            Self::Av1(configuration) => configuration.get_configuration(),
            Self::Avc(configuration) => configuration.get_configuration(),
        }
    }
}

impl AudioSequencePlayer {
    pub fn get_audio_configuration(&self) -> &dyn codecs::AudioConfiguration {
        match self {
            Self::Aac(configuration) => configuration.get_configuration(),
            Self::Opus(configuration) => configuration.get_configuration(),
        }
    }
}

impl From<<codecs::av1::Configuration as PlayableCodec>::Player<'static>> for VideoSequencePlayer {
    fn from(value: <codecs::av1::Configuration as PlayableCodec>::Player<'static>) -> Self {
        Self::Av1(value)
    }
}

impl From<<codecs::avc::Configuration as PlayableCodec>::Player<'static>> for VideoSequencePlayer {
    fn from(value: <codecs::avc::Configuration as PlayableCodec>::Player<'static>) -> Self {
        Self::Avc(value)
    }
}

impl From<<codecs::aac::Configuration as PlayableCodec>::Player<'static>> for AudioSequencePlayer {
    fn from(value: <codecs::aac::Configuration as PlayableCodec>::Player<'static>) -> Self {
        Self::Aac(value)
    }
}

impl From<<codecs::opus::Configuration as PlayableCodec>::Player<'static>> for AudioSequencePlayer {
    fn from(value: <codecs::opus::Configuration as PlayableCodec>::Player<'static>) -> Self {
        Self::Opus(value)
    }
}

#[derive(Debug)]
pub struct VideoSequencePlayerAsRtpPackets(VideoSequencePlayer);
#[derive(Debug)]
pub struct AudioSequencePlayerAsRtpPackets(AudioSequencePlayer);

impl From<VideoSequencePlayer> for VideoSequencePlayerAsRtpPackets {
    fn from(value: VideoSequencePlayer) -> Self {
        Self(value)
    }
}

impl From<AudioSequencePlayer> for AudioSequencePlayerAsRtpPackets {
    fn from(value: AudioSequencePlayer) -> Self {
        Self(value)
    }
}

impl Stream for VideoSequencePlayerAsRtpPackets {
    type Item = Arc<[RtpPacket]>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(match &mut self.as_mut().0 {
            VideoSequencePlayer::Av1(player) => {
                ready!(player.poll_next_unpin(cx)).map(|sample| sample.rtp_packets)
            }
            VideoSequencePlayer::Avc(player) => {
                ready!(player.poll_next_unpin(cx)).map(|sample| sample.rtp_packets)
            }
        })
    }
}

impl Stream for AudioSequencePlayerAsRtpPackets {
    type Item = Arc<[RtpPacket]>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(match &mut self.as_mut().0 {
            AudioSequencePlayer::Aac(player) => {
                ready!(player.poll_next_unpin(cx)).map(|sample| sample.rtp_packets)
            }
            AudioSequencePlayer::Opus(player) => {
                ready!(player.poll_next_unpin(cx)).map(|sample| sample.rtp_packets)
            }
        })
    }
}

impl Deref for VideoSequencePlayerAsRtpPackets {
    type Target = VideoSequencePlayer;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Deref for AudioSequencePlayerAsRtpPackets {
    type Target = AudioSequencePlayer;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for VideoSequencePlayerAsRtpPackets {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl DerefMut for AudioSequencePlayerAsRtpPackets {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

#[pin_project]
#[derive(Debug)]
pub struct SimpleSequencePlayer<C: codecs::Configuration> {
    configuration: C,

    #[pin]
    channel: BroadcastStream<SequenceSample<C>>,

    is_synced: bool,
}

impl<C: codecs::Configuration + 'static> Stream for SimpleSequencePlayer<C> {
    type Item = SequenceSample<C>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let mut this = self.project();

        loop {
            let result = ready!(this.channel.as_mut().poll_next(cx));

            match result {
                Some(Ok(sample)) => {
                    if *this.is_synced || sample.sample.is_sync() {
                        *this.is_synced = true;

                        break Poll::Ready(Some(sample));
                    }
                }
                Some(Err(BroadcastStreamRecvError::Lagged(_))) => *this.is_synced = false,
                None => break Poll::Ready(None),
            }
        }
    }
}

impl<C: codecs::Configuration + 'static> From<&Sequence<C>> for SimpleSequencePlayer<C> {
    fn from(value: &Sequence<C>) -> Self {
        Self {
            configuration: value.configuration.clone(),
            channel: BroadcastStream::new(value.channel.subscribe()),
            is_synced: false,
        }
    }
}

impl<C: codecs::Configuration + 'static> SimpleSequencePlayer<C> {
    pub const fn get_configuration(&self) -> &C {
        &self.configuration
    }
}

#[pin_project]
#[derive(Debug)]
pub struct AvcSequencePlayer {
    configuration: codecs::avc::Configuration,

    #[pin]
    channel: BroadcastStream<SequenceSample<codecs::avc::Configuration>>,

    is_decoder_refreshed: bool,
    to_drop: usize,
}

impl Stream for AvcSequencePlayer {
    type Item = SequenceSample<codecs::avc::Configuration>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let mut this = self.project();

        loop {
            let result = ready!(this.channel.as_mut().poll_next(cx));

            match result {
                Some(Ok(sample)) => {
                    if *this.is_decoder_refreshed || sample.sample.is_idr() {
                        if !sample.sample.is_idr() && *this.to_drop != 0 {
                            *this.to_drop -= 1;

                            continue;
                        }

                        *this.is_decoder_refreshed = true;

                        break Poll::Ready(Some(sample));
                    }
                }
                Some(Err(BroadcastStreamRecvError::Lagged(_))) => {
                    *this.to_drop = 10;

                    *this.is_decoder_refreshed = false;
                }
                None => break Poll::Ready(None),
            }
        }
    }
}

impl AvcSequencePlayer {
    pub const fn get_configuration(&self) -> &codecs::avc::Configuration {
        &self.configuration
    }
}

impl From<&Sequence<codecs::avc::Configuration>> for AvcSequencePlayer {
    fn from(value: &Sequence<codecs::avc::Configuration>) -> Self {
        Self {
            configuration: value.configuration.clone(),
            channel: BroadcastStream::new(value.channel.subscribe()),
            is_decoder_refreshed: false,
            to_drop: 0,
        }
    }
}
