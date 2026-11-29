use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use reqwest::header::{
    HeaderMap, HeaderName, HeaderValue, ACCEPT_ENCODING, CONTENT_RANGE, IF_RANGE, RANGE,
};
use reqwest::{Client, StatusCode};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

use crate::storage::db::SegmentRecord;
use crate::storage::part_file::{create_part_file, write_all_at};
use super::probe::{format_if_range_value, parse_content_range_start, ProbeInfo};
use super::segmenter::SegmentManager;
use super::single::{DownloadOutcome, ProgressUpdate, SingleStreamDownloader};

const MAX_SEGMENT_RETRIES: u32 = 4;

pub struct MultiSegmentDownloader {
    pub client: Client,
    pub probe: ProbeInfo,
    pub save_dir: PathBuf,
    pub num_segments: u32,
    pub min_segment_size: u64,
    pub headers: Vec<(String, String)>,
    pub initial_segments: Option<Vec<SegmentRecord>>,
    pub rate_limiter: Option<Arc<crate::engine::limiter::RateLimiter>>,
}

impl MultiSegmentDownloader {
    pub fn new(
        client: Client,
        probe: ProbeInfo,
        save_dir: PathBuf,
        num_segments: u32,
    ) -> Self {
        Self {
            client,
            probe,
            save_dir,
            num_segments: num_segments.clamp(1, 32),
            min_segment_size: 512 * 1024, // 512 KB
            headers: Vec::new(),
            initial_segments: None,
            rate_limiter: None,
        }
    }

    pub fn with_headers(mut self, headers: Vec<(String, String)>) -> Self {
        self.headers = headers;
        self
    }

    pub fn with_rate_limiter(mut self, limiter: Arc<crate::engine::limiter::RateLimiter>) -> Self {
        self.rate_limiter = Some(limiter);
        self
    }

    pub fn with_min_segment_size(mut self, min_size: u64) -> Self {
        self.min_segment_size = min_size;
        self
    }

    pub fn with_initial_segments(mut self, segs: Vec<SegmentRecord>) -> Self {
        if !segs.is_empty() {
            self.initial_segments = Some(segs);
        }
        self
    }

    /// Execute multi-segment download, falling back to single-stream if range is not supported
    pub async fn execute<F>(
        &self,
        cancel_token: Arc<AtomicBool>,
        on_progress: F,
    ) -> Result<DownloadOutcome>
    where
        F: FnMut(ProgressUpdate) + Send + 'static,
    {
        // Fallback to single stream if server does not support Range or file size is unknown/small
        let total_size = match self.probe.total_bytes {
            Some(size) if size >= 1024 * 1024 && self.probe.resumable => size,
            _ => {
                return self.execute_single_stream(cancel_token, on_progress).await;
            }
        };

        std::fs::create_dir_all(&self.save_dir)?;
        let part_path = self.save_dir.join(format!("{}.part", self.probe.file_name));
        let final_path = self.save_dir.join(&self.probe.file_name);

        // Pre-allocate or open existing part file without truncation
        let file = Arc::new(create_part_file(&part_path, total_size)?);

        let initial_mgr = if let Some(ref saved) = self.initial_segments {
            SegmentManager::from_saved_segments(total_size, self.min_segment_size, saved.clone())
        } else {
            SegmentManager::new(total_size, self.num_segments, self.min_segment_size)
        };

        let segment_mgr = Arc::new(Mutex::new(initial_mgr));
        let worker_cancel = Arc::new(AtomicBool::new(false));
        let range_rejected = Arc::new(AtomicBool::new(false));

        let mut worker_handles = Vec::with_capacity(self.num_segments as usize);

        for worker_id in 0..self.num_segments as usize {
            let ctx = WorkerContext {
                worker_id,
                client: self.client.clone(),
                url: self.probe.url.clone(),
                etag: self.probe.etag.clone(),
                last_modified: self.probe.last_modified.clone(),
                total_size,
                headers: self.headers.clone(),
                file: file.clone(),
                segment_mgr: segment_mgr.clone(),
                cancel_token: cancel_token.clone(),
                worker_cancel: worker_cancel.clone(),
                range_rejected: range_rejected.clone(),
                min_segment_size: self.min_segment_size,
                limiter: self.rate_limiter.clone(),
            };

            let handle = tokio::spawn(async move { worker_loop(ctx).await });
            worker_handles.push(handle);
        }

        // Progress aggregation loop (returns `on_progress` so fallback can reuse it cleanly)
        let seg_mgr_progress = segment_mgr.clone();
        let cancel_progress = cancel_token.clone();
        let worker_cancel_progress = worker_cancel.clone();
        let mut last_progress_time = Instant::now();
        let mut last_bytes = 0u64;

        let progress_task = tokio::spawn(async move {
            let mut progress_cb = on_progress;
            loop {
                tokio::time::sleep(Duration::from_millis(250)).await;
                let (downloaded, seg_records) = {
                    let mgr = seg_mgr_progress.lock().await;
                    let dl = mgr.total_downloaded();
                    let records: Vec<SegmentRecord> = mgr
                        .segments
                        .iter()
                        .map(|s| SegmentRecord {
                            download_id: String::new(),
                            idx: s.idx,
                            start_byte: s.start_byte,
                            end_byte: s.end_byte,
                            written: s.written,
                        })
                        .collect();
                    (dl, records)
                };

                let elapsed = last_progress_time.elapsed();
                let speed = if elapsed.as_secs_f64() > 0.0 {
                    ((downloaded.saturating_sub(last_bytes)) as f64 / elapsed.as_secs_f64()) as u64
                } else {
                    0
                };

                progress_cb(ProgressUpdate {
                    downloaded_bytes: downloaded,
                    total_bytes: Some(total_size),
                    speed_bps: speed,
                    segments: seg_records,
                });

                last_progress_time = Instant::now();
                last_bytes = downloaded;

                if downloaded >= total_size
                    || cancel_progress.load(Ordering::Relaxed)
                    || worker_cancel_progress.load(Ordering::Relaxed)
                {
                    break;
                }
            }
            progress_cb
        });

        // Wait for all workers
        let mut first_err: Option<anyhow::Error> = None;
        for handle in worker_handles {
            match handle.await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    worker_cancel.store(true, Ordering::Relaxed);
                    if first_err.is_none() {
                        first_err = Some(anyhow!("Worker failed: {}", e));
                    }
                }
                Err(e) => {
                    worker_cancel.store(true, Ordering::Relaxed);
                    if first_err.is_none() {
                        first_err = Some(anyhow!("Worker panicked: {}", e));
                    }
                }
            }
        }

        worker_cancel.store(true, Ordering::Relaxed);
        let recovered_on_progress = progress_task.await.ok();

        // If the server rejected Range (returned 200 OK or mismatched Content-Range), discard
        // preallocated `.part` bytes and transparently fall back to single-stream download.
        if range_rejected.load(Ordering::Relaxed) && !cancel_token.load(Ordering::Relaxed) {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            if let Some(cb) = recovered_on_progress {
                return self.execute_single_stream(cancel_token, cb).await;
            }
            return Err(anyhow!(
                "Server ignored Range requests; fallback failed to recover progress callback"
            ));
        }

        if let Some(err) = first_err {
            return Err(err);
        }

        if cancel_token.load(Ordering::Relaxed) {
            let downloaded = {
                let mgr = segment_mgr.lock().await;
                mgr.total_downloaded()
            };
            return Ok(DownloadOutcome::Paused {
                part_path,
                downloaded_bytes: downloaded,
            });
        }

        {
            let mgr = segment_mgr.lock().await;
            if let Err(reason) = mgr.verify_invariants() {
                return Err(anyhow!("Segment invariant check failed: {}", reason));
            }
            if !mgr.is_all_completed() {
                return Err(anyhow!("Download incomplete after all workers exited"));
            }
        }

        file.sync_all()?;
        if file.metadata()?.len() != total_size {
            return Err(anyhow!(
                "Downloaded size mismatch: expected {} bytes",
                total_size
            ));
        }
        drop(file);

        // Finalize: Calculate hash and rename
        finalize_download(&part_path, &final_path)
    }

    async fn execute_single_stream<F>(
        &self,
        cancel_token: Arc<AtomicBool>,
        on_progress: F,
    ) -> Result<DownloadOutcome>
    where
        F: FnMut(ProgressUpdate),
    {
        let mut single = SingleStreamDownloader::new(
            self.client.clone(),
            self.probe.url.clone(),
            self.save_dir.clone(),
            self.probe.file_name.clone(),
            self.probe.etag.clone(),
            self.probe.total_bytes,
        )
        .with_headers(self.headers.clone());
        if let Some(ref lim) = self.rate_limiter {
            single = single.with_rate_limiter(lim.clone());
        }
        single.execute(cancel_token, on_progress).await
    }
}

struct WorkerContext {
    worker_id: usize,
    client: Client,
    url: String,
    etag: Option<String>,
    last_modified: Option<String>,
    total_size: u64,
    headers: Vec<(String, String)>,
    file: Arc<File>,
    segment_mgr: Arc<Mutex<SegmentManager>>,
    cancel_token: Arc<AtomicBool>,
    worker_cancel: Arc<AtomicBool>,
    range_rejected: Arc<AtomicBool>,
    min_segment_size: u64,
    limiter: Option<Arc<crate::engine::limiter::RateLimiter>>,
}

async fn worker_loop(ctx: WorkerContext) -> Result<()> {
    loop {
        if ctx.cancel_token.load(Ordering::Relaxed) || ctx.worker_cancel.load(Ordering::Relaxed) {
            break;
        }

        // Claim existing unassigned segment or dynamically split an active segment
        let segment = {
            let mut mgr = ctx.segment_mgr.lock().await;
            if let Some(seg) = mgr.claim_next_segment(ctx.worker_id) {
                Some(seg)
            } else {
                mgr.try_dynamic_split(ctx.worker_id, ctx.min_segment_size)
            }
        };

        let seg = match segment {
            Some(s) => s,
            None => break,
        };

        let mut retries = 0u32;

        loop {
            if ctx.cancel_token.load(Ordering::Relaxed) || ctx.worker_cancel.load(Ordering::Relaxed)
            {
                let mut mgr = ctx.segment_mgr.lock().await;
                mgr.release_segment(seg.idx);
                return Ok(());
            }

            let seg_snapshot = {
                let mgr = ctx.segment_mgr.lock().await;
                match mgr.get_segment(seg.idx) {
                    Some(s) => s,
                    None => break,
                }
            };

            let mut current_offset = seg_snapshot.start_byte + seg_snapshot.written;
            if current_offset > seg_snapshot.end_byte {
                let mut mgr = ctx.segment_mgr.lock().await;
                mgr.mark_completed(seg.idx);
                break;
            }

            let mut req_headers = HeaderMap::new();
            for (k, v) in &ctx.headers {
                if let (Ok(name), Ok(val)) =
                    (HeaderName::from_bytes(k.as_bytes()), HeaderValue::from_str(v))
                {
                    req_headers.insert(name, val);
                }
            }
            req_headers.insert(ACCEPT_ENCODING, HeaderValue::from_static("identity"));

            let range_val = format!("bytes={}-{}", current_offset, seg_snapshot.end_byte);
            if let Ok(hv) = HeaderValue::from_str(&range_val) {
                req_headers.insert(RANGE, hv);
            }
            if let Some(if_range) =
                format_if_range_value(ctx.etag.as_deref(), ctx.last_modified.as_deref())
            {
                if let Ok(hv) = HeaderValue::from_str(&if_range) {
                    req_headers.insert(IF_RANGE, hv);
                }
            }

            let resp = match ctx.client.get(&ctx.url).headers(req_headers).send().await {
                Ok(r) => r,
                Err(e) => {
                    retries += 1;
                    if retries > MAX_SEGMENT_RETRIES {
                        let mut mgr = ctx.segment_mgr.lock().await;
                        mgr.release_segment(seg.idx);
                        return Err(anyhow!("Worker {} network error: {}", ctx.worker_id, e));
                    }
                    tokio::time::sleep(Duration::from_millis(300 * retries as u64)).await;
                    continue;
                }
            };

            let status = resp.status();
            if status == StatusCode::PARTIAL_CONTENT {
                if let Some(cr_start) = resp
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(parse_content_range_start)
                {
                    if cr_start != current_offset {
                        ctx.range_rejected.store(true, Ordering::Relaxed);
                        ctx.worker_cancel.store(true, Ordering::Relaxed);
                        let mut mgr = ctx.segment_mgr.lock().await;
                        mgr.release_segment(seg.idx);
                        return Err(anyhow!(
                            "Worker {} Content-Range start {} != expected {}",
                            ctx.worker_id,
                            cr_start,
                            current_offset
                        ));
                    }
                }
            } else if status == StatusCode::OK {
                let covers_entire_file_from_zero =
                    current_offset == 0 && seg_snapshot.end_byte + 1 == ctx.total_size;
                if !covers_entire_file_from_zero {
                    ctx.range_rejected.store(true, Ordering::Relaxed);
                    ctx.worker_cancel.store(true, Ordering::Relaxed);
                    let mut mgr = ctx.segment_mgr.lock().await;
                    mgr.release_segment(seg.idx);
                    return Err(anyhow!(
                        "Worker {} received 200 OK instead of 206 Partial Content for range {}",
                        ctx.worker_id,
                        range_val
                    ));
                }
            } else if status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
                retries += 1;
                if retries > MAX_SEGMENT_RETRIES {
                    let mut mgr = ctx.segment_mgr.lock().await;
                    mgr.release_segment(seg.idx);
                    return Err(anyhow!(
                        "Worker {} failed after retries with HTTP {}",
                        ctx.worker_id,
                        status
                    ));
                }
                tokio::time::sleep(Duration::from_millis(400 * retries as u64)).await;
                continue;
            } else {
                let mut mgr = ctx.segment_mgr.lock().await;
                mgr.release_segment(seg.idx);
                return Err(anyhow!(
                    "Worker {} received unexpected HTTP status {}",
                    ctx.worker_id,
                    status
                ));
            }

            let mut stream = resp.bytes_stream();
            let mut bytes_this_attempt = 0u64;
            let mut stream_err: Option<reqwest::Error> = None;

            while let Some(chunk_res) = stream.next().await {
                if ctx.cancel_token.load(Ordering::Relaxed)
                    || ctx.worker_cancel.load(Ordering::Relaxed)
                {
                    break;
                }

                let chunk = match chunk_res {
                    Ok(c) => c,
                    Err(e) => {
                        stream_err = Some(e);
                        break;
                    }
                };

                let current_seg_end = {
                    let mgr = ctx.segment_mgr.lock().await;
                    mgr.get_segment(seg.idx)
                        .map(|s| s.end_byte)
                        .unwrap_or(seg_snapshot.end_byte)
                };

                if current_offset > current_seg_end {
                    // Segment was dynamically truncated
                    break;
                }

                let max_write = (current_seg_end - current_offset + 1) as usize;
                let to_write = chunk.len().min(max_write);

                if to_write > 0 {
                    if let Some(ref limiter) = ctx.limiter {
                        limiter.acquire(to_write).await;
                    }
                    write_all_at(&ctx.file, current_offset, &chunk[..to_write])?;
                    current_offset += to_write as u64;
                    bytes_this_attempt += to_write as u64;

                    let mut mgr = ctx.segment_mgr.lock().await;
                    mgr.record_progress(seg.idx, to_write as u64);
                }

                if current_offset > current_seg_end {
                    break;
                }
            }

            if ctx.cancel_token.load(Ordering::Relaxed) || ctx.worker_cancel.load(Ordering::Relaxed)
            {
                let mut mgr = ctx.segment_mgr.lock().await;
                mgr.release_segment(seg.idx);
                return Ok(());
            }

            let is_done = {
                let mgr = ctx.segment_mgr.lock().await;
                mgr.get_segment(seg.idx).map(|s| s.is_done()).unwrap_or(true)
            };

            if is_done {
                let mut mgr = ctx.segment_mgr.lock().await;
                mgr.mark_completed(seg.idx);
                break;
            }

            // Stream ended early or encountered a transient read error before reaching end_byte
            if let Some(err) = stream_err {
                retries += 1;
                if retries > MAX_SEGMENT_RETRIES {
                    let mut mgr = ctx.segment_mgr.lock().await;
                    mgr.release_segment(seg.idx);
                    return Err(anyhow!(
                        "Worker {} stream interrupted: {}",
                        ctx.worker_id,
                        err
                    ));
                }
                tokio::time::sleep(Duration::from_millis(300 * retries as u64)).await;
            } else if bytes_this_attempt == 0 {
                retries += 1;
                if retries > MAX_SEGMENT_RETRIES {
                    let mut mgr = ctx.segment_mgr.lock().await;
                    mgr.release_segment(seg.idx);
                    return Err(anyhow!(
                        "Worker {} stalled before completing segment {}",
                        ctx.worker_id,
                        seg.idx
                    ));
                }
                tokio::time::sleep(Duration::from_millis(200 * retries as u64)).await;
            }
        }
    }

    Ok(())
}

fn finalize_download(part_path: &Path, final_path: &Path) -> Result<DownloadOutcome> {
    let mut hasher = Sha256::new();
    let mut f = File::open(part_path)?;
    let mut buffer = [0u8; 64 * 1024];
    let mut total = 0u64;

    loop {
        let n = f.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        total += n as u64;
    }

    let hash_bytes = hasher.finalize();
    let sha256_hex = format!("{:x}", hash_bytes);

    if final_path.exists() {
        std::fs::remove_file(final_path)?;
    }
    std::fs::rename(part_path, final_path)?;

    Ok(DownloadOutcome::Completed {
        final_path: final_path.to_path_buf(),
        total_bytes: total,
        sha256_hex,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        extract::State,
        http::{HeaderMap as AxumHeaders, StatusCode as AxumStatus},
        response::Response,
        routing::get,
        Router,
    };

    #[derive(Clone)]
    struct TestServerState {
        payload: Arc<Vec<u8>>,
        strict_etag: String,
        force_200_on_nonzero_range: bool,
    }

    async fn serve_file(
        State(state): State<TestServerState>,
        headers: AxumHeaders,
    ) -> Response<Body> {
        let len = state.payload.len();
        let range_hdr = headers.get("range").and_then(|v| v.to_str().ok());
        let if_range_hdr = headers.get("if-range").and_then(|v| v.to_str().ok());
        let if_range_ok = if_range_hdr.map(|v| v == state.strict_etag).unwrap_or(true);

        if let (Some(r), true) = (range_hdr, if_range_ok) {
            if let Some(spec) = r.strip_prefix("bytes=") {
                let (s, e) = spec.split_once('-').unwrap_or(("0", ""));
                let start: usize = s.parse().unwrap_or(0);
                let end: usize = if e.is_empty() {
                    len - 1
                } else {
                    e.parse::<usize>().unwrap_or(len - 1).min(len - 1)
                };
                if !(state.force_200_on_nonzero_range && start > 0) && start <= end && end < len {
                    let slice = state.payload[start..=end].to_vec();
                    return Response::builder()
                        .status(AxumStatus::PARTIAL_CONTENT)
                        .header("Content-Length", slice.len())
                        .header("Content-Range", format!("bytes {}-{}/{}", start, end, len))
                        .header("Accept-Ranges", "bytes")
                        .header("ETag", &state.strict_etag)
                        .body(Body::from(slice))
                        .unwrap();
                }
            }
        }

        Response::builder()
            .status(AxumStatus::OK)
            .header("Content-Length", len)
            .header("Accept-Ranges", "bytes")
            .header("ETag", &state.strict_etag)
            .body(Body::from(state.payload.as_ref().clone()))
            .unwrap()
    }

    async fn spawn_mock_server(state: TestServerState) -> String {
        let app = Router::new().route("/archive.zip", get(serve_file)).with_state(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        format!("http://{}/archive.zip", addr)
    }

    #[tokio::test]
    async fn test_multisegment_strict_quoted_if_range_and_200_fallback_no_corruption() {
        // Distinct 1.5 MB deterministic payload so byte-0 repetition at offset >= 512 KB fails loudly
        let total_len = 1_572_864usize;
        let payload: Vec<u8> = (0..total_len)
            .map(|i| ((i * 31 + (i >> 8) * 17) & 0xFF) as u8)
            .collect();
        let expected_hash = format!("{:x}", Sha256::digest(&payload));

        // 1. Strict server expecting exact quoted ETag in If-Range (even if probe stored unquoted)
        let url1 = spawn_mock_server(TestServerState {
            payload: Arc::new(payload.clone()),
            strict_etag: "\"63f0fc12-3374c9\"".to_string(),
            force_200_on_nonzero_range: false,
        })
        .await;

        let tmp = tempfile::tempdir().unwrap();
        let client = Client::new();
        let probe = super::super::probe::probe_url(&client, &url1, &[]).await.unwrap();
        assert_eq!(probe.etag.as_deref(), Some("\"63f0fc12-3374c9\""));

        let dl = MultiSegmentDownloader::new(client.clone(), probe, tmp.path().to_path_buf(), 6);
        let cancel = Arc::new(AtomicBool::new(false));
        let out = dl.execute(cancel, |_| {}).await.unwrap();
        match out {
            DownloadOutcome::Completed { sha256_hex, total_bytes, .. } => {
                assert_eq!(total_bytes, total_len as u64);
                assert_eq!(sha256_hex, expected_hash);
            }
            _ => panic!("Expected completed download"),
        }

        // 2. Server that ignores Range for non-zero offsets (returns 200 OK): must fall back to
        // SingleStreamDownloader instead of writing byte 0 at segment offsets!
        let url2 = spawn_mock_server(TestServerState {
            payload: Arc::new(payload),
            strict_etag: "\"etag-v2\"".to_string(),
            force_200_on_nonzero_range: true,
        })
        .await;

        let tmp2 = tempfile::tempdir().unwrap();
        let probe2 = super::super::probe::probe_url(&client, &url2, &[]).await.unwrap();
        let dl2 = MultiSegmentDownloader::new(client, probe2, tmp2.path().to_path_buf(), 6);
        let cancel2 = Arc::new(AtomicBool::new(false));
        let out2 = dl2.execute(cancel2, |_| {}).await.unwrap();
        match out2 {
            DownloadOutcome::Completed { sha256_hex, total_bytes, .. } => {
                assert_eq!(total_bytes, total_len as u64);
                assert_eq!(sha256_hex, expected_hash);
            }
            _ => panic!("Expected fallback completed download"),
        }
    }
}
