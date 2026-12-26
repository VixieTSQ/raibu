use std::{mem, ops::Deref};

use rtsp_types::{
    headers::{Require, TypedHeader, Unsupported, PROXY_REQUIRE},
    Response, StatusCode, Version,
};
use thiserror::Error;

use crate::protocols::NodeContext;

#[derive(Clone)]
pub struct RequestCtx<'a> {
    cseq: rtsp_types::headers::CSeq,
    request: rtsp_types::Request<&'a [u8]>,
    node_context: &'a NodeContext,
}

impl<'a> RequestCtx<'a> {
    pub fn new(
        request: rtsp_types::Request<&'a [u8]>,
        node_context: &'a NodeContext,
    ) -> Result<Self, RequestCtxError> {
        let Some(cseq): Option<rtsp_types::headers::CSeq> = request.typed_header()? else {
            return Err(RequestCtxError::NoCSeq);
        };

        if !matches!(request.version(), Version::V1_0) {
            // TODO: Should support 2.0?

            return Err(RequestCtxError::WellFormedInvalidRequest {
                response: rtsp_types::Response::builder(
                    Version::V1_0,
                    StatusCode::RTSPVersionNotSupported,
                )
                .typed_header(&cseq)
                .empty(),
            });
        }

        if let Some(mut required) = request.typed_header::<Require>()? {
            return Err(RequestCtxError::WellFormedInvalidRequest {
                response: rtsp_types::Response::builder(
                    Version::V1_0,
                    rtsp_types::StatusCode::OptionNotSupported,
                )
                .typed_header(&Unsupported::from(mem::take(&mut *required)))
                .typed_header(&cseq)
                .empty(),
            });
        }

        if let Some(required) = request.header(&PROXY_REQUIRE) {
            return Err(RequestCtxError::WellFormedInvalidRequest {
                response: rtsp_types::Response::builder(
                    Version::V1_0,
                    rtsp_types::StatusCode::OptionNotSupported,
                )
                .header(PROXY_REQUIRE, required.as_str())
                .typed_header(&cseq)
                .empty(),
            });
        }

        if !request.body().is_empty() {
            return Err(RequestCtxError::WellFormedInvalidRequest {
                response: rtsp_types::Response::builder(
                    Version::V1_0,
                    rtsp_types::StatusCode::UnsupportedMediaType,
                )
                .typed_header(&cseq)
                .empty(),
            });
        }

        Ok(Self {
            cseq,
            request,
            node_context,
        })
    }

    pub const fn get_node_context(&self) -> &NodeContext {
        self.node_context
    }
}

impl<'a> Deref for RequestCtx<'a> {
    type Target = rtsp_types::Request<&'a [u8]>;

    fn deref(&self) -> &Self::Target {
        &self.request
    }
}

pub struct ResponseBuilder(rtsp_types::ResponseBuilder);

impl ResponseBuilder {
    pub fn new(status: StatusCode) -> Self {
        Self(rtsp_types::Response::builder(
            rtsp_types::Version::V1_0,
            status,
        ))
    }

    pub fn typed_header<H: TypedHeader>(self, header: &H) -> Self {
        Self(self.0.typed_header(header))
    }

    #[allow(clippy::needless_pass_by_value)]
    pub fn empty(self, request: RequestCtx) -> Response<String> {
        self.0.typed_header(&request.cseq).build(String::new())
    }

    #[allow(clippy::needless_pass_by_value)]
    pub fn build<Body: AsRef<[u8]>>(self, request: RequestCtx, body: Body) -> Response<Body> {
        self.0.typed_header(&request.cseq).build(body)
    }
}

#[derive(Debug, Error)]
pub enum RequestCtxError {
    #[error(transparent)]
    HeaderParseError(#[from] rtsp_types::headers::HeaderParseError),

    #[error("Request had no CSeq header")]
    NoCSeq,

    #[error("Request was well formed but otherwise invalid")]
    WellFormedInvalidRequest {
        response: Response<rtsp_types::Empty>,
    },
}
