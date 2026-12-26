use futures::future::{pending, OptionFuture};
use raibu_rtmp::message::{command::ClientCommandMessage, data::Data, AudioPacket, VideoPacket};
use tokio::select;

use crate::protocols::{
    rtmp::connection::{
        net_stream::{Error, Job, NetStream},
        ClientCapabilities,
    },
    NodeContext,
};

use super::BitrateLimiter;

#[derive(Debug)]
pub struct NetStreamList {
    list: [Option<NetStream>; 4],
    send_handle: raibu_rtmp::SendHandle,
    bitrate_limiter: BitrateLimiter,
    client_capabilities: ClientCapabilities,
    node_context: NodeContext,
}

impl NetStreamList {
    pub fn new(
        send_handle: raibu_rtmp::SendHandle,
        bitrate_limiter: BitrateLimiter,
        node_context: NodeContext,
    ) -> Self {
        Self {
            list: Default::default(),
            send_handle,
            bitrate_limiter,
            client_capabilities: ClientCapabilities::default(),
            node_context,
        }
    }

    pub fn set_client_capabilities(&mut self, client_capabilities: &ClientCapabilities) {
        self.client_capabilities = client_capabilities.clone();

        for net_stream in self.list.iter_mut().flatten() {
            net_stream.set_client_capabilities(client_capabilities.clone());
        }
    }

    pub async fn on_job(&mut self) -> Result<Job<'_>, Error> {
        let [stream_0, stream_1, stream_2, stream_3] = &mut self.list;

        select! {
            Some(res) = OptionFuture::from(stream_0.as_mut().map(NetStream::get_job)) => res,
            Some(res) = OptionFuture::from(stream_1.as_mut().map(NetStream::get_job)) => res,
            Some(res) = OptionFuture::from(stream_2.as_mut().map(NetStream::get_job)) => res,
            Some(res) = OptionFuture::from(stream_3.as_mut().map(NetStream::get_job)) => res,

            else => {
                pending::<()>().await;

                unreachable!();
            }
        }
    }

    pub fn next_id(&self) -> u32 {
        let mut current_id = 0;

        loop {
            if self.list.iter().any(|stream_handle| {
                stream_handle
                    .as_ref()
                    .is_some_and(|handle| handle.id() == current_id)
            }) {
                current_id += 1;

                continue;
            }

            break;
        }

        current_id
    }

    fn get_stream(&mut self, id: u32) -> Result<&mut NetStream, Error> {
        // Stupid, but lifetimes be lifetimes.
        if let Some(index) = self
            .list
            .iter()
            .flatten()
            .position(|stream_handle| stream_handle.id() == id)
        {
            return Ok(self.list[index].as_mut().unwrap());
        }

        for slot in &mut self.list {
            if slot
                .as_ref()
                .is_some_and(|stream_handle| !stream_handle.is_idle())
            {
                continue;
            }

            return Ok(slot.insert(NetStream::new(
                id,
                self.node_context.clone(),
                self.send_handle.clone(),
                self.client_capabilities.clone(),
                self.bitrate_limiter.clone(),
            )));
        }

        Err(Error::TooManyNetStreams)
    }

    pub async fn on_video(&mut self, id: u32, packet: VideoPacket) -> Result<(), Error> {
        self.get_stream(id)?.on_video(packet).await?;

        Ok(())
    }

    pub async fn on_audio(&mut self, id: u32, packet: AudioPacket) -> Result<(), Error> {
        self.get_stream(id)?.on_audio(packet).await?;

        Ok(())
    }

    pub fn set_buffer_length(&mut self, id: u32, length: u32) -> Result<(), Error> {
        self.get_stream(id)?.set_buffer_length(length);

        Ok(())
    }

    pub async fn handle_data(&mut self, id: u32, data: Data) -> Result<(), Error> {
        self.get_stream(id)?.handle_data(data).await?;

        Ok(())
    }

    /// `command` must not be command for `NetConnection`.
    pub async fn handle_command(
        &mut self,
        id: u32,
        command: ClientCommandMessage,
    ) -> Result<(), Error> {
        self.get_stream(id)?.handle_command(command).await?;

        Ok(())
    }

    pub fn delete_stream(&mut self, id: u32) {
        if let Some(stream_handle) = self.list.iter_mut().find(|stream_handle| {
            stream_handle
                .as_ref()
                .is_some_and(|stream_handle| stream_handle.id() == id)
        }) {
            *stream_handle = None;
        }
    }
}
