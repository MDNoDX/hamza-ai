//! The owner's local Uzbek voice server (`~/ai-voice/jarvis/server.py`): speech-to-text
//! (BuzzASR/uzbek) and speech generation (OmniVoice) on this Mac, 127.0.0.1 only.
//!
//! Protocol: `POST /stt` (WAV body) → `{"text"}`; `POST /tts` (`{"text","steps"}`) → WAV;
//! `GET /status` → loaded models. Every request carries the server's per-launch bearer token,
//! read from `~/ai-voice/.server-token` (0600, written by the server) at request time; it is
//! never stored, logged or sent anywhere else. Models load lazily and unload when idle on the
//! server side (one heavy model at a time).

use std::path::PathBuf;

use async_trait::async_trait;
use serde_json::{Value, json};

use super::openai_compat::decode_pcm16;
use super::{bad_response, join_url, send};
use crate::error::{ProviderError, ProviderErrorKind};
use crate::provider::Provider;
use crate::registry::ProviderEntry;
use crate::types::{
    ApiKey, ChatRequest, ChatStream, Speech, SpeechRequest, TranscribeRequest, Transcript, Usage,
};

/// OmniVoice writes 24 kHz mono WAV.
const TTS_RATE: u32 = 24_000;
/// The server refuses longer text.
const TTS_MAX_CHARS: usize = 2000;

pub struct LocalVoiceProvider {
    entry: ProviderEntry,
    client: reqwest::Client,
    token_file: Option<PathBuf>,
}

impl LocalVoiceProvider {
    pub fn new(entry: ProviderEntry, client: reqwest::Client) -> Self {
        let token_file =
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join("ai-voice/.server-token"));
        Self {
            entry,
            client,
            token_file,
        }
    }

    /// For tests: read the token from another file.
    pub fn with_token_file(mut self, path: PathBuf) -> Self {
        self.token_file = Some(path);
        self
    }

    fn id(&self) -> &str {
        &self.entry.id
    }

    /// The server's current token, or "not running" when it has none.
    fn token(&self) -> Result<ApiKey, ProviderError> {
        let not_running = || {
            ProviderError::new(
                ProviderErrorKind::Network,
                self.id(),
                "the local voice server is not running (start ~/ai-voice/jarvis/serve.sh)",
            )
        };
        let path = self.token_file.as_ref().ok_or_else(not_running)?;
        let raw = std::fs::read_to_string(path).map_err(|_| not_running())?;
        let t = raw.trim();
        // The server writes 43 characters; a short token could not be redacted from errors.
        if t.len() < 16 || !t.chars().all(|c| c.is_ascii_graphic()) {
            return Err(not_running());
        }
        Ok(ApiKey::new(t))
    }

    fn request(
        &self,
        rb: reqwest::RequestBuilder,
        token: &ApiKey,
    ) -> Result<reqwest::RequestBuilder, ProviderError> {
        let mut v = reqwest::header::HeaderValue::from_str(&format!("Bearer {}", token.expose()))
            .map_err(|_| bad_response(self.id(), "bad server token"))?;
        v.set_sensitive(true);
        Ok(rb.header(reqwest::header::AUTHORIZATION, v))
    }

    fn url(&self, path: &str) -> String {
        join_url(&self.entry.base_url, path)
    }
}

#[async_trait]
impl Provider for LocalVoiceProvider {
    fn id(&self) -> &str {
        &self.entry.id
    }

    async fn chat(&self, _req: ChatRequest) -> Result<ChatStream, ProviderError> {
        Err(ProviderError::new(
            ProviderErrorKind::InvalidRequest,
            self.id(),
            "the local voice server does not chat",
        ))
    }

    /// The registry's models when the server answers `/status`; an error when it is down.
    async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let token = self.token()?;
        let rb = self.request(self.client.get(self.url("/status")), &token)?;
        send(rb, self.id(), &self.entry.base_url, Some(&token)).await?;
        Ok(self.entry.models.iter().map(|m| m.id.clone()).collect())
    }

    async fn transcribe(&self, req: TranscribeRequest) -> Result<Transcript, ProviderError> {
        let token = self.token()?;
        let rb = self.request(
            self.client
                .post(self.url("/stt"))
                .header(reqwest::header::CONTENT_TYPE, "audio/wav")
                .body(req.wav),
            &token,
        )?;
        let v: Value = send(rb, self.id(), &self.entry.base_url, Some(&token))
            .await?
            .json()
            .await
            .map_err(|_| bad_response(self.id(), "transcript is not valid JSON"))?;
        let text = v
            .get("text")
            .and_then(Value::as_str)
            .ok_or_else(|| bad_response(self.id(), "no text in the transcript"))?;
        Ok(Transcript {
            text: text.trim().to_owned(),
            usage: Usage::default(),
        })
    }

    async fn synthesize(&self, req: SpeechRequest) -> Result<Speech, ProviderError> {
        let text = req.text.trim();
        if text.is_empty() || text.chars().count() > TTS_MAX_CHARS {
            return Err(ProviderError::new(
                ProviderErrorKind::InvalidRequest,
                self.id(),
                "text is empty or longer than the local voice server accepts",
            ));
        }
        let token = self.token()?;
        let rb = self.request(
            self.client
                .post(self.url("/tts"))
                .json(&json!({"text": text, "steps": 32})),
            &token,
        )?;
        let bytes = send(rb, self.id(), &self.entry.base_url, Some(&token))
            .await?
            .bytes()
            .await
            .map_err(|_| bad_response(self.id(), "speech response was cut short"))?;
        let (samples, sample_rate) = decode_pcm16(&bytes, TTS_RATE)
            .filter(|(s, _)| !s.is_empty())
            .ok_or_else(|| bad_response(self.id(), "speech is not 16-bit PCM WAV"))?;
        Ok(Speech {
            samples,
            sample_rate,
            usage: Usage::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::ProviderRegistry;

    fn provider(token_file: PathBuf, base: &str) -> LocalVoiceProvider {
        let mut entry = ProviderRegistry::builtin()
            .unwrap()
            .provider("ai-voice")
            .unwrap()
            .clone();
        entry.base_url = base.to_owned();
        LocalVoiceProvider::new(entry, reqwest::Client::new()).with_token_file(token_file)
    }

    /// A one-shot HTTP server: answers one request and returns what it received.
    async fn serve_once(
        status: &'static str,
        ctype: &'static str,
        body: Vec<u8>,
    ) -> (String, tokio::task::JoinHandle<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 65536];
            let mut got = Vec::new();
            loop {
                let n = sock.read(&mut buf).await.unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).to_string();
                if let Some(h) = text.find("\r\n\r\n") {
                    let len = text[..h]
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length: ")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if got.len() >= h + 4 + len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            sock.write_all(head.as_bytes()).await.unwrap();
            sock.write_all(&body).await.unwrap();
            String::from_utf8_lossy(&got).to_string()
        });
        (format!("http://{addr}"), task)
    }

    #[tokio::test]
    async fn without_a_token_the_server_is_reported_as_not_running() {
        let dir = tempfile::tempdir().unwrap();
        let p = provider(dir.path().join("missing"), "http://127.0.0.1:9");
        let e = p.list_models().await.unwrap_err();
        assert_eq!(e.kind, ProviderErrorKind::Network);
        assert!(e.message.contains("not running"));
    }

    #[tokio::test]
    async fn speech_and_transcripts_use_the_token_and_decode_wav() {
        let dir = tempfile::tempdir().unwrap();
        let token = dir.path().join("t");
        std::fs::write(&token, "tok-0123456789abcdef\n").unwrap(); // gitleaks:allow (fake test value)

        // 24 kHz, 4 samples of 16-bit PCM.
        let mut wav = Vec::new();
        let data: Vec<u8> = [0i16, 16384, -16384, 0]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&24_000u32.to_le_bytes());
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data);

        let (base, seen) = serve_once("200 OK", "audio/wav", wav).await;
        let s = provider(token.clone(), &base)
            .synthesize(SpeechRequest {
                model: "omnivoice".into(),
                text: "Salom".into(),
                voice: None,
            })
            .await
            .unwrap();
        assert_eq!((s.samples.len(), s.sample_rate), (4, 24_000));
        let req = seen.await.unwrap();
        assert!(req.starts_with("POST /tts "));
        assert!(
            req.contains("authorization: Bearer tok-0123456789abcdef")
                || req.contains("Authorization: Bearer tok-0123456789abcdef")
        );
        assert!(req.contains(r#""text":"Salom""#));

        let (base, seen) = serve_once(
            "200 OK",
            "application/json",
            br#"{"text":" Salom dunyo ","secs":1.2}"#.to_vec(),
        )
        .await;
        let t = provider(token.clone(), &base)
            .transcribe(TranscribeRequest {
                model: "buzzasr-uzbek".into(),
                wav: b"RIFF....".to_vec(),
                instruction: String::new(),
            })
            .await
            .unwrap();
        assert_eq!(t.text, "Salom dunyo");
        assert!(seen.await.unwrap().starts_with("POST /stt "));

        // A rejected token never appears in the error.
        let (base, _seen) = serve_once(
            "401 Unauthorized",
            "application/json",
            br#"{"error":"unauthorized tok-0123456789abcdef"}"#.to_vec(),
        )
        .await;
        let e = provider(token, &base).list_models().await.unwrap_err();
        assert_eq!(e.kind, ProviderErrorKind::Auth);
        assert!(!e.to_string().contains("tok-0123456789abcdef"));
    }
}
