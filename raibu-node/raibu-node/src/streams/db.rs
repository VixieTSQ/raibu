use std::{
    fmt::{Debug, Display},
    marker::PhantomData,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

use convex::{ConvexClient, FunctionResult, QuerySubscription};
use pin_project_lite::pin_project;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;
use tokio_stream::Stream;
use tracing::trace;

mod de;
mod ser;

#[derive(Clone)]
pub(super) struct Database {
    handle: ConvexClient,
}

impl Database {
    pub async fn new(database_url: &str) -> Result<Self, Error> {
        Ok(Self {
            handle: ConvexClient::new(database_url).await?,
        })
    }

    pub async fn mutation<Args: Mutation>(&mut self, args: Args) -> Result<Args::Result, Error> {
        let result = args
            .serialize(&mut ser::Serializer)
            .expect("impl Mutation must serialize infallibly");
        let convex::Value::Object(args) = result else {
            unreachable!()
        };

        let result = self.handle.mutation(Args::FUNCTION_PATH, args).await?;
        let result = match result {
            FunctionResult::ErrorMessage(error) => Err(Error::UnexpectedFunctionError(error)),
            FunctionResult::ConvexError(error) => {
                Err(Error::UnexpectedFunctionError(error.message))
            }
            FunctionResult::Value(value) => Ok(value),
        }?;

        de::Deserializer::from_convex_value::<Args::Result>(result).map_err(|err| {
            Error::UnexpectedFunctionError(match err {
                SerdeError::Message(err) => err,
            })
        })
    }

    pub async fn query<Args: Query>(&mut self, args: Args) -> Result<QueryWrapper<Args>, Error> {
        let result = args
            .serialize(&mut ser::Serializer)
            .expect("impl Mutation must serialize infallibly");
        let convex::Value::Object(args) = result else {
            unreachable!()
        };

        Ok(QueryWrapper {
            subscription: self.handle.subscribe(Args::FUNCTION_PATH, args).await?,
            _query: PhantomData,
        })
    }
}

impl Debug for Database {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Database").finish()
    }
}

/// Must serialize infallibly into a map
pub trait Mutation: Serialize {
    const FUNCTION_PATH: &'static str;

    type Result: DeserializeOwned;
}

pub trait Query: Serialize {
    const FUNCTION_PATH: &'static str;

    type Result: DeserializeOwned;
}

pin_project! {
    #[must_use]
    pub struct QueryWrapper<Q: Query> {
        #[pin]
        subscription: QuerySubscription,
        _query: PhantomData<Q>,
    }
}

impl<Q: Query> Stream for QueryWrapper<Q> {
    type Item = Result<Q::Result, super::DatabaseError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.as_mut()
            .project()
            .subscription
            .poll_next(cx)
            .map(|opt| {
                opt.map(|result| {
                    trace!("{:?}", result);

                    let result = match result {
                        FunctionResult::ErrorMessage(error) => {
                            Err(Error::UnexpectedFunctionError(error))
                        }
                        FunctionResult::ConvexError(error) => {
                            Err(Error::UnexpectedFunctionError(error.message))
                        }
                        FunctionResult::Value(value) => Ok(value),
                    }?;

                    de::Deserializer::from_convex_value::<Q::Result>(result).map_err(|err| {
                        Error::UnexpectedFunctionError(match err {
                            SerdeError::Message(err) => err,
                        })
                    })
                })
            })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.subscription.size_hint()
    }
}

impl<Q: Query> Debug for QueryWrapper<Q> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QueryWrapper")
            .field("_query", &Q::FUNCTION_PATH)
            .finish()
    }
}

#[derive(Debug, Error)]
pub enum SerdeError {
    #[error("{0}")]
    Message(String),
}
impl serde::ser::Error for SerdeError {
    fn custom<T: Display>(msg: T) -> Self {
        Self::Message(msg.to_string())
    }
}
impl serde::de::Error for SerdeError {
    fn custom<T: Display>(msg: T) -> Self {
        Self::Message(msg.to_string())
    }
}

pub mod get_server {
    use serde::{Deserialize, Serialize};

    use super::Query;

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Args<'a> {
        pub api_key: &'a str,
    }

    impl Query for Args<'_> {
        const FUNCTION_PATH: &'static str = "servers/index:getServer";

        type Result = Option<Result>;
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Result {
        pub domain: String,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ActiveStreamId(Arc<str>);

pub mod get_stream {
    use serde::{Deserialize, Serialize};

    use super::{ActiveStreamId, Query};

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Args<'a> {
        pub api_key: &'a str,
        pub active_stream_id: ActiveStreamId,
    }

    impl Query for Args<'_> {
        const FUNCTION_PATH: &'static str = "user/stream/activeStream:getStream";

        type Result = Option<Result>;
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Result {
        #[serde(rename = "publicStreamKey")]
        pub _public_stream_key: String,
        pub current_stream: Option<ActiveStreamId>,
        pub capabilities: Capabilities,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Capabilities {
        pub max_bitrate: Bitrate,
        pub max_concurrent_viewers: f64,
    }

    #[derive(Deserialize)]
    #[serde(variant_identifier)]
    pub enum Bitrate {
        #[serde(rename = "3000 kbps")]
        Kbps3000,
        #[serde(rename = "6000 kbps")]
        Kbps6000,
        #[serde(rename = "8000 kbps")]
        Kbps8000,
    }
}

pub mod start_stream {
    use std::sync::Arc;

    use serde::{Deserialize, Serialize};
    use thiserror::Error;

    use super::{ActiveStreamId, Mutation};

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Args<'a> {
        pub api_key: &'a str,
        pub private_stream_key: String,
    }

    impl Mutation for Args<'_> {
        const FUNCTION_PATH: &'static str = "user/stream/activeStream:startStream";

        type Result = Result;
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    #[serde(rename_all_fields = "camelCase")]
    #[serde(tag = "status")]
    pub enum Result {
        Error {
            error: Error,
        },
        Success {
            public_stream_key: Arc<str>,
            active_stream_id: ActiveStreamId,
            capabilities: super::get_stream::Capabilities,
        },
    }

    #[derive(Debug, Error, Deserialize)]
    pub enum Error {
        #[error("Stream not found")]
        #[serde(rename = "Stream does not exist")]
        StreamNotFound,
        #[error("User is publishing too many concurrent streams")]
        #[serde(rename = "Too many concurrent streams")]
        TooManyConcurrentStreams,
        #[error("Stream is already online")]
        #[serde(rename = "Stream is already active")]
        StreamAlreadyActive,
        #[error("Unknown error")]
        #[serde(other)]
        Unknown,
    }
}

pub mod set_stream_ready {
    use serde::{Deserialize, Serialize};
    use thiserror::Error;

    use super::{ActiveStreamId, Mutation};

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Args<'a, 'b> {
        pub api_key: &'a str,
        pub active_stream_id: &'b ActiveStreamId,
    }

    impl Mutation for Args<'_, '_> {
        const FUNCTION_PATH: &'static str = "user/stream/activeStream:setStreamReady";

        type Result = Result;
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    #[serde(rename_all_fields = "camelCase")]
    #[serde(tag = "status")]
    pub enum Result {
        Error { error: Error },
        Success {},
    }

    #[derive(Debug, Error, Deserialize)]
    pub enum Error {
        #[error("Stream not found")]
        #[serde(rename = "Stream does not exist")]
        StreamNotFound,
        #[error("Unknown error")]
        #[serde(other)]
        Unknown,
    }
}

pub mod heartbeat_stream {
    use serde::{Deserialize, Serialize};
    use thiserror::Error;

    use super::{ActiveStreamId, Mutation};

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Args<'a, 'b> {
        pub api_key: &'a str,
        pub active_stream_id: &'b ActiveStreamId,
    }

    impl Mutation for Args<'_, '_> {
        const FUNCTION_PATH: &'static str = "user/stream/activeStream:heartbeatStream";

        type Result = Result;
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    #[serde(rename_all_fields = "camelCase")]
    #[serde(tag = "status")]
    pub enum Result {
        Error { error: Error },
        Success {},
    }

    #[derive(Debug, Error, Deserialize)]
    pub enum Error {
        #[error("Stream not found")]
        #[serde(rename = "Stream does not exist")]
        StreamNotFound,
        #[error("Unknown error")]
        #[serde(other)]
        Unknown,
    }
}

pub mod stop_stream {
    use serde::{Deserialize, Serialize};
    use thiserror::Error;

    use super::{ActiveStreamId, Mutation};

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Args<'a, 'b> {
        pub api_key: &'a str,
        pub active_stream_id: &'b ActiveStreamId,
    }

    impl Mutation for Args<'_, '_> {
        const FUNCTION_PATH: &'static str = "user/stream/activeStream:stopStream";

        type Result = Result;
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    #[serde(rename_all_fields = "camelCase")]
    #[serde(tag = "status")]
    pub enum Result {
        Error { error: Error },
        Success {},
    }

    #[derive(Debug, Error, Deserialize)]
    pub enum Error {
        #[error("Stream not found")]
        #[serde(rename = "Stream does not exist")]
        StreamNotFound,
        #[error("Unknown error")]
        #[serde(other)]
        Unknown,
    }
}

#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    Connection(#[from] anyhow::Error),
    #[error("Database function failed with unexpected error: {0}")]
    UnexpectedFunctionError(String),
}
