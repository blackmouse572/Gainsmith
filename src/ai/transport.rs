//! Rig's HTTP transport on Laravel's HTTP client, so Rig's requests share the app's client, its proxy
//! settings and its fakes in tests.

use laravel::http::client::{self, PendingRequest};
use laravel::stream::StreamExt;
use rig_core::http_client::{
    Bytes, Error, HttpClientExt, LazyBody, MultipartForm, Request, Response, Result, StreamingResponse,
};

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LaravelHttp;

impl HttpClientExt for LaravelHttp {
    fn send(&self, request: Request<Bytes>) -> impl Future<Output = Result<Response<LazyBody>>> + Send + 'static {
        let pending = pending(request);
        async move {
            let response = pending.send().await.map_err(failed)?;
            if !response.successful() {
                return Err(Error::non_success_with_details(
                    response.status(),
                    response.headers().clone(),
                    response.text().into_owned(),
                ));
            }

            let mut head = Response::builder().status(response.status());
            if let Some(headers) = head.headers_mut() {
                *headers = response.headers().clone();
            }
            let body = response.bytes().clone();
            let body: LazyBody = Box::pin(async move { Ok(body) });
            head.body(body).map_err(Error::Protocol)
        }
    }

    // The trait asks for a 'static future, which an async fn borrowing &self isn't.
    #[allow(clippy::manual_async_fn)]
    fn send_multipart(
        &self,
        _request: Request<MultipartForm>,
    ) -> impl Future<Output = Result<Response<LazyBody>>> + Send + 'static {
        async {
            Err(Error::permanent(
                "Gainsmith sends no multipart requests to its AI provider",
            ))
        }
    }

    fn send_streaming(&self, request: Request<Bytes>) -> impl Future<Output = Result<StreamingResponse>> + Send {
        let pending = pending(request);
        async move {
            let response = pending.stream().await.map_err(failed)?;
            if !response.successful() {
                let response = response.into_response().await.map_err(failed)?;
                return Err(Error::non_success_with_details(
                    response.status(),
                    response.headers().clone(),
                    response.text().into_owned(),
                ));
            }

            let mut head = Response::builder().status(response.status());
            if let Some(headers) = head.headers_mut() {
                *headers = response.headers().clone();
            }
            let chunks = response.chunks().map(|chunk| chunk.map_err(failed));
            head.body(chunks.boxed()).map_err(Error::Protocol)
        }
    }
}

fn pending(request: Request<Bytes>) -> PendingRequest {
    let (parts, body) = request.into_parts();
    let content_type = parts
        .headers
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/json")
        .to_owned();
    let headers: Vec<(String, String)> = parts
        .headers
        .iter()
        .filter(|(name, _)| *name != "content-type")
        .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_owned())))
        .collect();

    let pending = client::request(parts.method, parts.uri.to_string()).headers(headers);
    if body.is_empty() {
        pending
    } else {
        pending.body(body, content_type)
    }
}

/// No reply at all: Rig reports it as a transport failure, which the app shows as unreachable.
fn failed(error: client::Error) -> Error {
    Error::transient(error)
}
