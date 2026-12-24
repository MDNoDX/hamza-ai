//! Live check of skills and spoken answers against the real local Ollama (qwen3:8b), through the
//! full core. Run on the Mac with:
//!   cargo test -p hamza-core --test live_skills -- --ignored --nocapture
//! The model is unloaded at the end (16 GB RAM rule).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};
use std::time::Instant;

use hamza_core::AppCore;
use hamza_core::ipc::{ChatEventView as E, ChatSendRequest};
use hamza_core::keychain::MemorySecretStore;

/// Answer so far, announced skill, time to the first text in ms.
type Seen = (String, Option<String>, Option<u128>);

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a running Ollama with qwen3:8b"]
async fn live_skills_and_spoken_answers() {
    let tmp = tempfile::tempdir().unwrap();
    let core = AppCore::open_with(
        &tmp.path().join("d"),
        tmp.path(),
        Arc::new(MemorySecretStore::new()),
    )
    .unwrap();
    // (conversation, message, spoken, skill that must be announced)
    let turns = [
        (
            "a",
            "Bu gapni inglizchaga tarjima qil: Ertaga soat uchda uchrashamiz.",
            true,
            Some("tarjimon"),
        ),
        (
            "a",
            "Endi buni: Kechikib qolsam, xabar beraman.",
            true,
            None,
        ),
        ("b", "Fotosintezni sodda tushuntir.", true, Some("ustoz")),
        ("c", "Salom, ishlaring qalay?", true, None),
        (
            "d",
            "Mijozga xat yozib ber: buyurtma ikki kunga kechikadi.",
            false,
            Some("xat-yozuvchi"),
        ),
    ];
    let mut failed = Vec::new();
    let start = Instant::now();
    assert!(core.chat_warm("uz", true).await.unwrap());
    println!("warm-up {} ms", start.elapsed().as_millis());
    for (i, (conversation, text, spoken, skill)) in turns.into_iter().enumerate() {
        let start = Instant::now();
        let seen: Arc<Mutex<Seen>> = Arc::default();
        let s = seen.clone();
        let denier = core.clone();
        let sink: hamza_core::EventSink = Arc::new(move |ev: E| {
            if let E::ApprovalRequested { approval_id, .. } = &ev {
                // Nobody is here to answer: say no, off the sink's thread.
                let (core, run, id) = (denier.clone(), format!("r{i}"), approval_id.clone());
                tokio::spawn(async move {
                    while !core.approval_respond(&run, &id, false, false) {
                        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                    }
                });
            }
            let mut seen = s.lock().unwrap();
            match ev {
                E::TextDelta { text } => {
                    seen.2.get_or_insert(start.elapsed().as_millis());
                    seen.0.push_str(&text);
                }
                E::Notice { code, provider } if code == "skill_used" => seen.1 = provider,
                _ => {}
            }
        });
        let sum = core
            .chat_send(
                ChatSendRequest {
                    run_id: format!("r{i}"),
                    conversation_id: conversation.into(),
                    text: text.into(),
                    locale: "uz".into(),
                    local_only: true,
                    model: None,
                    spoken,
                },
                sink,
            )
            .await
            .unwrap();
        let (answer, used, first) = seen.lock().unwrap().clone();
        println!(
            "\n[{i}] spoken={spoken} skill={used:?} outcome={} first text {first:?} ms, all {} ms, {} chars\n{answer}",
            sum.outcome,
            start.elapsed().as_millis(),
            answer.chars().count()
        );
        if sum.outcome != "ok" || answer.trim().is_empty() || used.as_deref() != skill {
            failed.push(format!("{i}: outcome or skill"));
        }
        let usage = core.usage_recent(1).unwrap();
        println!(
            "tokens in {:?}, out {:?}",
            usage[0].input_tokens, usage[0].output_tokens
        );
        if i < 2 && !answer.to_lowercase().contains(["tomorrow", "late"][i]) {
            failed.push(format!("{i}: not translated"));
        }
        // A small model does not always obey; the reading voice leaves the marks out.
        if spoken
            && ["**", "\n#", "\n- ", "```"]
                .iter()
                .any(|m| answer.contains(m))
        {
            println!("note: markdown in a spoken answer");
        }
    }
    let _ = std::process::Command::new("curl")
        .args([
            "-s",
            "http://127.0.0.1:11434/api/generate",
            "-d",
            r#"{"model":"qwen3:8b","keep_alive":0}"#,
        ])
        .output();
    assert!(failed.is_empty(), "{failed:?}");
}
