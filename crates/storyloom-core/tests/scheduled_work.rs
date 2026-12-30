use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use storyloom_core::hardware::{HardwareInfo, HardwareProbe};
use storyloom_core::paths::AppPaths;
use storyloom_core::resources::GIB;
use storyloom_core::scheduler::{self, Job, Kind, MemoryDecision, Priority};
use storyloom_core::{
    GenerateRequest, MediaRequest, ModelSetupDraft, ProfileDraft, ProfileKind, Runtime,
};

struct Probe(Arc<AtomicU64>);

impl HardwareProbe for Probe {
    fn os(&self) -> String {
        "test".into()
    }
    fn arch(&self) -> String {
        "aarch64".into()
    }
    fn sysctl(&self, key: &str) -> Option<String> {
        match key {
            "hw.memsize" => Some((64 * GIB).to_string()),
            "hw.logicalcpu" => Some("8".into()),
            _ => None,
        }
    }
    fn displays_json(&self) -> Option<String> {
        None
    }
    fn available_memory(&self, _total: u64) -> Option<u64> {
        Some(self.0.load(Ordering::SeqCst))
    }
}

fn wait_background() {
    let start = Instant::now();
    while storyloom_core::background::pending() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "background memory work did not finish"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn desktop_queue_defers_and_combines_memory_and_reports_waiting() {
    std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::from_home(dir.path());
    let available = Arc::new(AtomicU64::new(60 * GIB));
    let runtime = Runtime::with_parts(
        paths.clone(),
        Box::new(Probe(available.clone())),
        Box::new(storyloom_core::fetch::HttpDownloader),
        Box::new(storyloom_core::runners::StdProcessRunner),
    );
    runtime.enable_mocks().unwrap();
    let setup = runtime
        .save_setup(ModelSetupDraft {
            name: "Mock".into(),
            model_id: storyloom_core::MOCK_CHAT_MODEL_ID.into(),
            summarization: Some(true),
            memory_extraction: Some(true),
            ..ModelSetupDraft::default()
        })
        .unwrap();
    let user = runtime
        .save_profile(ProfileDraft {
            kind: Some(ProfileKind::User),
            name: "Ana".into(),
            ..ProfileDraft::default()
        })
        .unwrap();
    let ai = runtime
        .save_profile(ProfileDraft {
            kind: Some(ProfileKind::Ai),
            name: "Mara".into(),
            media_frequency: Some("off".into()),
            model_setup_id: Some(setup.id.clone()),
            ..ProfileDraft::default()
        })
        .unwrap();
    let chat = runtime.start_chat(&user.id, &ai.id).unwrap();

    let statuses = Arc::new(Mutex::new(Vec::<String>::new()));
    let recorded = statuses.clone();
    scheduler::set_status_listener(move |phase| recorded.lock().unwrap().push(phase.into()));
    scheduler::enable();
    let restored = storyloom_core::background::MemoryTask {
        chat_id: "deleted-before-restart".into(),
        persona_id: ai.id.clone(),
        model_id: storyloom_core::MOCK_CHAT_MODEL_ID.into(),
        settings: runtime.settings().unwrap(),
        setup: runtime.list_setups().unwrap().remove(0),
        turns: Vec::new(),
        summary_sources: Vec::new(),
        cleanup: false,
    };
    std::fs::write(
        paths.home.join("pending-memory.json"),
        serde_json::to_vec(&vec![restored]).unwrap(),
    )
    .unwrap();
    storyloom_core::background::start(&paths);
    wait_background();
    assert!(!paths.home.join("pending-memory.json").exists());

    // Hold the queue as foreground work so background memory cannot start.
    let foreground = scheduler::ForegroundScope::enter();
    for index in 0..6 {
        let sent = runtime
            .send_chat(
                &chat.id,
                &format!("We are standing in the lantern room. Turn {index}."),
            )
            .unwrap();
        assert!(sent
            .messages
            .iter()
            .any(|message| message.role == "assistant"));
    }
    assert!(storyloom_core::background::pending());
    assert!(paths.home.join("pending-memory.json").is_file());
    assert!(storyloom_core::store::list_summaries(&paths, &chat.id)
        .unwrap()
        .is_empty());
    drop(foreground);
    wait_background();
    let summaries = storyloom_core::store::list_summaries(&paths, &chat.id).unwrap();
    assert!(!summaries.is_empty());
    assert!(summaries.iter().all(|summary| !summary
        .text
        .contains(storyloom_core::background::MEMORY_SEPARATOR)));
    assert!(!paths.home.join("pending-memory.json").exists());

    // A separate memory model uses a separate, still combined, extraction pass.
    let mut settings = runtime.settings().unwrap();
    settings.use_mock = true;
    settings.save(&paths).unwrap();
    let mut separate = runtime.list_setups().unwrap().remove(0);
    separate.memory_model_id = Some(storyloom_core::MOCK_CHAT_MODEL_ID.into());
    separate.summarization = false;
    let active = storyloom_core::store::active_stored_messages(&paths, &chat.id).unwrap();
    storyloom_core::background::enqueue(
        &paths,
        storyloom_core::background::MemoryTask {
            chat_id: chat.id.clone(),
            persona_id: ai.id.clone(),
            model_id: storyloom_core::MOCK_CHAT_MODEL_ID.into(),
            settings: settings.clone(),
            setup: separate.clone(),
            turns: vec![storyloom_core::background::Turn {
                user_id: Some(active[active.len() - 2].id.clone()),
                reply_id: Some(active[active.len() - 1].id.clone()),
            }],
            summary_sources: Vec::new(),
            cleanup: true,
        },
    );
    wait_background();

    // Deleted conversations discard their pending memory work.
    storyloom_core::background::enqueue(
        &paths,
        storyloom_core::background::MemoryTask {
            chat_id: "missing-chat".into(),
            persona_id: ai.id.clone(),
            model_id: storyloom_core::MOCK_CHAT_MODEL_ID.into(),
            settings: settings.clone(),
            setup: separate,
            turns: Vec::new(),
            summary_sources: Vec::new(),
            cleanup: false,
        },
    );
    wait_background();

    let media = |model: &str| MediaRequest {
        prompt: "A harbor".into(),
        model_id: Some(model.into()),
        image_path: None,
        strength: None,
        negative: None,
        persona_reference: false,
        references: Vec::new(),
    };
    runtime
        .generate_image(media(storyloom_core::MOCK_IMAGE_MODEL_ID))
        .unwrap();
    runtime
        .generate_audio(media(storyloom_core::MOCK_AUDIO_MODEL_ID))
        .unwrap();

    // A queued reply reports that it is waiting and can be stopped.
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let holder = std::thread::spawn(move || {
        let _permit = scheduler::acquire(
            Job::new("other", 0, Kind::Text),
            &mut |_| Ok(MemoryDecision::Ready),
            &|| false,
            &mut |_| Ok(()),
        )
        .unwrap();
        ready_tx.send(()).unwrap();
        let _ = release_rx.recv();
    });
    ready_rx.recv().unwrap();
    let mut seen = Vec::new();
    let stopped = runtime
        .send_chat_stream_status(
            &chat.id,
            "Hello again",
            |_| Ok(()),
            |phase| {
                seen.push(phase.to_string());
                if phase == "waiting" {
                    runtime.request_stop()?;
                }
                Ok(())
            },
        )
        .unwrap();
    assert!(seen.iter().any(|phase| phase == "waiting"));
    assert_eq!(stopped.messages.last().unwrap().text, "Hello again");
    release_tx.send(()).unwrap();
    holder.join().unwrap();
    wait_background();

    // Memory admission checks.
    let hardware: HardwareInfo = runtime.hardware();
    let probe = Probe(available.clone());
    let job = Job::new("large", 40 * GIB, Kind::Text);
    assert_eq!(
        storyloom_core::resources::schedule_memory(&job, &[], &settings, &hardware, &probe)
            .unwrap(),
        MemoryDecision::Ready
    );
    available.store(10 * GIB, Ordering::SeqCst);
    assert_eq!(
        storyloom_core::resources::schedule_memory(&job, &[], &settings, &hardware, &probe)
            .unwrap(),
        MemoryDecision::Insufficient
    );
    let active = scheduler::acquire(
        Job {
            model: "image".into(),
            bytes: 8 * GIB,
            kind: Kind::Image,
            priority: Priority::Foreground,
        },
        &mut |_| Ok(MemoryDecision::Ready),
        &|| false,
        &mut |_| Ok(()),
    )
    .unwrap();
    let small = Job::new("small", 4 * GIB, Kind::Text);
    let mut decision = None;
    // Another thread checks memory while this thread holds the image permit.
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let mut observed = None;
            let result = scheduler::acquire(
                small.clone(),
                &mut |running| {
                    observed = Some(storyloom_core::resources::schedule_memory(
                        &small, running, &settings, &hardware, &probe,
                    )?);
                    Err(storyloom_core::Error::msg("checked"))
                },
                &|| false,
                &mut |_| Ok(()),
            );
            assert!(result.is_err());
            observed
        });
        decision = handle.join().unwrap();
    });
    assert_eq!(decision, Some(MemoryDecision::Wait));
    drop(active);

    // Pacing suspends and resumes a real child process.
    #[cfg(unix)]
    {
        let permit = scheduler::acquire(
            Job::new("paced", 0, Kind::Text),
            &mut |_| Ok(MemoryDecision::Ready),
            &|| false,
            &mut |_| Ok(()),
        )
        .unwrap();
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("10")
            .spawn()
            .unwrap();
        scheduler::attach_process(child.id());
        scheduler::start_pacing();
        std::thread::sleep(Duration::from_millis(100));
        drop(permit);
        let state = std::process::Command::new("/bin/ps")
            .args(["-o", "stat=", "-p", &child.id().to_string()])
            .output()
            .unwrap();
        assert!(!String::from_utf8_lossy(&state.stdout)
            .trim()
            .starts_with('T'));
        scheduler::detach_process(child.id());
        child.kill().unwrap();
        child.wait().unwrap();
    }

    {
        let _chat = scheduler::ChatStatusScope::enter();
        scheduler::report_waiting("waiting-memory").unwrap();
        assert_eq!(
            statuses.lock().unwrap().last().map(String::as_str),
            Some("waiting-memory")
        );
    }

    // A user request suspends background work and interrupts it when memory is short.
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let background = std::thread::spawn(move || {
        let _scope = scheduler::BackgroundScope::enter();
        let permit = scheduler::acquire(
            Job::new("background", GIB, Kind::Text),
            &mut |_| Ok(MemoryDecision::Ready),
            &|| false,
            &mut |_| Ok(()),
        )
        .unwrap();
        let mut child = {
            #[cfg(unix)]
            {
                std::process::Command::new("/bin/sleep")
                    .arg("10")
                    .spawn()
                    .unwrap()
            }
            #[cfg(windows)]
            {
                std::process::Command::new("ping")
                    .args(["-n", "10", "127.0.0.1"])
                    .stdout(std::process::Stdio::null())
                    .spawn()
                    .unwrap()
            }
        };
        scheduler::attach_process(child.id());
        ready_tx.send(child.id()).unwrap();
        release_rx.recv().unwrap();
        let preempted = scheduler::current_preempted();
        scheduler::detach_process(child.id());
        child.kill().unwrap();
        child.wait().unwrap();
        drop(permit);
        preempted
    });
    ready_rx.recv().unwrap();
    assert!(scheduler::other_text_active());
    assert!(!scheduler::current_preempted());
    let foreground = scheduler::ForegroundScope::enter();
    assert!(scheduler::foreground_busy());
    drop(foreground);
    assert!(!scheduler::foreground_busy());

    available.store(60 * GIB, Ordering::SeqCst);
    let image = Job::new("image", 2 * GIB, Kind::Image);
    let checks = AtomicU64::new(0);
    let foreground = scheduler::ForegroundScope::enter();
    std::thread::scope(|scope| {
        let waiter = scope.spawn(|| {
            scheduler::acquire(
                image.clone(),
                &mut |running| {
                    if checks.fetch_add(1, Ordering::SeqCst) == 0 {
                        Ok(MemoryDecision::Wait)
                    } else {
                        storyloom_core::resources::schedule_memory(
                            &image, running, &settings, &hardware, &probe,
                        )
                    }
                },
                &|| false,
                &mut |_| Ok(()),
            )
            .map(drop)
        });
        let start = Instant::now();
        while !waiter.is_finished() && start.elapsed() < Duration::from_millis(500) {
            std::thread::sleep(Duration::from_millis(10));
        }
        release_tx.send(()).unwrap();
        waiter.join().unwrap().unwrap();
    });
    drop(foreground);
    assert!(background.join().unwrap());
    assert!(!scheduler::other_text_active());

    // Desktop headroom applies even with optional guardrails off.
    available.store(GIB, Ordering::SeqCst);
    let mut relaxed = settings.clone();
    relaxed.guardrails = "off".into();
    assert_eq!(
        storyloom_core::resources::schedule_memory(&job, &[], &relaxed, &hardware, &probe).unwrap(),
        MemoryDecision::Insufficient
    );
    assert_eq!(
        storyloom_core::resources::schedule_memory(&image, &[], &settings, &hardware, &probe)
            .unwrap(),
        MemoryDecision::Insufficient
    );
    assert_eq!(storyloom_core::resident::held_estimated_bytes(), 0);

    available.store(60 * GIB, Ordering::SeqCst);
    assert_eq!(
        storyloom_core::resources::schedule_memory(&job, &[], &relaxed, &hardware, &probe).unwrap(),
        MemoryDecision::Ready
    );

    // Embedding work also passes through the queue.
    let embedding_dir = tempfile::tempdir().unwrap();
    let embedding_paths = AppPaths::from_home(embedding_dir.path());
    embedding_paths.ensure_layout().unwrap();
    let embedding_file = embedding_dir.path().join("embed.gguf");
    std::fs::write(&embedding_file, b"embedding").unwrap();
    storyloom_core::models::save_installed(
        &embedding_paths,
        &[storyloom_core::InstalledModel {
            id: "test-embed".into(),
            name: "Test embedding".into(),
            format: storyloom_core::ModelFormat::Gguf,
            path: embedding_file,
            size_bytes: 9,
        }],
    )
    .unwrap();
    let embedder = storyloom_core::embed_runtime::memory_embedder(&embedding_paths)
        .unwrap()
        .unwrap();
    let session = storyloom_core::image_job::ImageSession::begin(&embedding_paths).unwrap();
    assert!(embedder.embed("harbor").is_err());
    drop(session);

    let generated = runtime
        .generate(GenerateRequest {
            prompt: "Hello".into(),
            model_id: Some(storyloom_core::MOCK_CHAT_MODEL_ID.into()),
            image_path: None,
        })
        .unwrap();
    assert!(!generated.text.is_empty());
    scheduler::shutdown();
}
