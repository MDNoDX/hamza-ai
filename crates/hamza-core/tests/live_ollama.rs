//! Live acceptance checks against the real local Ollama (qwen3:8b) through the full core:
//! router → agent → policy gate → audit → ledger → tasks. Run on the Mac with:
//!   cargo test -p hamza-core --test live_ollama -- --ignored --nocapture --test-threads=1
//! The model is unloaded at the end (16 GB RAM rule).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hamza_core::AppCore;
use hamza_core::ipc::{ChatEventView as E, ChatSendRequest};
use hamza_core::keychain::MemorySecretStore;

type Events = Arc<Mutex<Vec<E>>>;

fn open() -> (AppCore, tempfile::TempDir) {
    let tmp = tempfile::tempdir().unwrap();
    let core = AppCore::open_with(
        &tmp.path().join("d"),
        tmp.path(),
        Arc::new(MemorySecretStore::new()),
    )
    .unwrap();
    (core, tmp)
}

fn req(run: &str, conv: &str, text: &str) -> ChatSendRequest {
    ChatSendRequest {
        run_id: run.into(),
        conversation_id: conv.into(),
        text: text.into(),
        locale: "uz".into(),
        local_only: true,
        model: None,
        spoken: false,
    }
}

/// Collects events; approves every approval request of its run when `approve` is set.
fn sink(core: &AppCore, run: &str, approve: bool) -> (Events, hamza_core::EventSink) {
    let events: Events = Arc::default();
    let e = events.clone();
    let core = core.clone();
    let run = run.to_owned();
    let sink: hamza_core::EventSink = Arc::new(move |ev: E| {
        if approve && let E::ApprovalRequested { approval_id, .. } = &ev {
            let (core, run, id) = (core.clone(), run.clone(), approval_id.clone());
            tokio::spawn(async move {
                for _ in 0..400 {
                    if core.approval_respond(&run, &id, true, false) {
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            });
        }
        if std::env::var_os("HAMZA_LIVE_TRACE").is_some() && !matches!(ev, E::TextDelta { .. }) {
            eprintln!(
                "event: {}",
                format!("{ev:?}").chars().take(300).collect::<String>()
            );
        }
        e.lock().unwrap().push(ev);
    });
    (events, sink)
}

fn text_of(events: &Events) -> String {
    events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            E::TextDelta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn unload() {
    // keep_alive 0 unloads the model now.
    let _ = std::process::Command::new("curl")
        .args([
            "-s",
            "http://127.0.0.1:11434/api/generate",
            "-d",
            r#"{"model":"qwen3:8b","keep_alive":0}"#,
        ])
        .output();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a running Ollama with qwen3:8b"]
async fn live_chat_tool_plan_and_cancel() {
    let (core, tmp) = open();

    // 1. Plain chat, streamed, recorded in the ledger.
    let (ev, s) = sink(&core, "live-1", false);
    let t0 = Instant::now();
    let sum = core
        .chat_send(req("live-1", "c1", "Bir qisqa jumlada salomlash."), s)
        .await
        .unwrap();
    println!("chat: outcome={} in {:?}", sum.outcome, t0.elapsed());
    println!("chat text: {}", text_of(&ev));
    assert_eq!(sum.outcome, "ok");
    assert!(!text_of(&ev).trim().is_empty());
    let usage = core.usage_recent(5).unwrap();
    println!("ledger: {:?}", usage.first());
    assert_eq!(usage[0].provider, "ollama");
    assert!(usage[0].output_tokens.is_some());

    // 2. Tool call through the policy gate, approved by the user.
    let (ev, s) = sink(&core, "live-2", true);
    let sum = core
        .chat_send(
            req(
                "live-2",
                "c2",
                "Hozir soat necha? Javob berishdan oldin system_time vositasini chaqir.",
            ),
            s,
        )
        .await
        .unwrap();
    let evs = ev.lock().unwrap().clone();
    let asked = evs.iter().any(|e| matches!(e, E::ApprovalRequested { .. }));
    let ran = evs
        .iter()
        .any(|e| matches!(e, E::ToolFinished { ok: true, tool, .. } if tool == "system_time"));
    println!(
        "tool: outcome={} asked={asked} ran={ran} text={}",
        sum.outcome,
        text_of(&ev)
    );
    let audit = core.audit_summary(30).unwrap();
    for r in audit
        .recent
        .iter()
        .filter(|r| r.capability == "system.time")
    {
        println!(
            "audit: seq={} decision={} outcome={}",
            r.seq, r.decision, r.outcome
        );
    }
    assert!(
        asked && ran,
        "the model should call system_time through the gate"
    );

    // 3. A structured plan: persisted DAG executed in order.
    let (ev, s) = sink(&core, "live-3", true);
    let sum = core
        .chat_send(
            req(
                "live-3",
                "c3",
                "plan_submit vositasi bilan ikki bosqichli reja tuz va bajar: 1) system_time bilan \
                 vaqtni bil; 2) notes_create bilan \"kun\" sarlavhali eslatma yarat, ichiga vaqtni yoz.",
            ),
            s,
        )
        .await
        .unwrap();
    let evs = ev.lock().unwrap().clone();
    let plan = evs.iter().find_map(|e| match e {
        E::PlanCreated { task_id, steps, .. } => Some((*task_id, steps.len())),
        _ => None,
    });
    let steps: Vec<String> = evs
        .iter()
        .filter_map(|e| match e {
            E::StepStatus { idx, status, .. } => Some(format!("{idx}:{status:?}")),
            _ => None,
        })
        .collect();
    println!(
        "plan: outcome={} plan={plan:?} steps={steps:?}",
        sum.outcome
    );
    let notes = tmp.path().join("d/workspace/notes");
    let files: Vec<_> = std::fs::read_dir(&notes)
        .map(|d| d.filter_map(Result::ok).map(|e| e.file_name()).collect())
        .unwrap_or_default();
    println!("notes dir: {files:?}");
    if let Some((task_id, _)) = plan {
        let tasks = core.tasks_recent(10).unwrap();
        if let Some(t) = tasks.iter().find(|t| t.id == task_id) {
            println!(
                "persisted plan task {}: status={} steps={:?}",
                t.id, t.status, t.steps
            );
        }
    }

    // 4. Cancel during a real stream: time from cancel to the run ending.
    let (ev, s) = sink(&core, "live-4", false);
    let c = core.clone();
    let run = tokio::spawn(async move {
        c.chat_send(
            req(
                "live-4",
                "c4",
                "Oʻzbekiston tarixi haqida juda batafsil, kamida 800 soʻzli maqola yoz.",
            ),
            s,
        )
        .await
    });
    let wait = Instant::now();
    while text_of(&ev).is_empty() && wait.elapsed() < Duration::from_secs(120) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let t_cancel = Instant::now();
    assert!(core.chat_cancel("live-4"));
    let sum = run.await.unwrap().unwrap();
    let stop = t_cancel.elapsed();
    println!(
        "cancel during stream: outcome={} stopped in {stop:?}",
        sum.outcome
    );
    assert_eq!(sum.outcome, "cancelled");
    assert!(stop < Duration::from_secs(1), "cancel took {stop:?}");
    let usage = core.usage_recent(1).unwrap();
    println!("ledger after cancel: outcome={}", usage[0].outcome);

    unload();
    let _ = plan;
}

/// Phase 11 acceptance: the local model reads a real public page through `web_fetch` (approved)
/// and answers briefly in Uzbek, citing the page's address instead of pasting it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a running Ollama with qwen3:8b and the internet"]
async fn live_web_page_summary_cites_its_source() {
    let (core, _tmp) = open();
    let (events, sink) = sink(&core, "run-web", true);
    let started = Instant::now();
    core.chat_send(
        req(
            "run-web",
            "conv-web",
            "Shu sahifani oʻqib, asosiy fikrlarini manbasini koʻrsatib qisqacha aytib ber: \
             https://uz.wikipedia.org/wiki/Toshkent",
        ),
        sink,
    )
    .await
    .unwrap();
    let answer = text_of(&events);
    let tools: Vec<_> = events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            E::ToolFinished { tool, ok, .. } => Some((tool.clone(), *ok)),
            _ => None,
        })
        .collect();
    unload();
    println!(
        "--- {} s, {} chars, tools {tools:?}\n{answer}",
        started.elapsed().as_secs(),
        answer.chars().count()
    );
    assert!(tools.contains(&("web_fetch".to_owned(), true)), "{tools:?}");
    assert!(
        answer.contains("uz.wikipedia.org/wiki/Toshkent"),
        "no source: {answer}"
    );
    assert!(
        answer.chars().count() < 4000,
        "too long: {}",
        answer.chars().count()
    );
}
