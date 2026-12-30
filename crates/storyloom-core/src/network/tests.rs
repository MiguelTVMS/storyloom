use std::io::{Error as IoError, ErrorKind};
use std::path::Path;

use serde_json::json;
use tempfile::{tempdir, TempDir};

use super::jobs::JobFile;
use super::*;
use crate::fetch::Downloader;
use crate::generate::GenerateRequest;
use crate::hardware::HardwareProbe;
use crate::media::MediaRequest;
use crate::runners::{InstalledRunner, ProcessOutput, ProcessRunner};
use crate::settings::Settings;

struct Probe;
impl HardwareProbe for Probe {
    fn os(&self) -> String {
        "macos".into()
    }
    fn arch(&self) -> String {
        "aarch64".into()
    }
    fn sysctl(&self, key: &str) -> Option<String> {
        match key {
            "hw.memsize" => Some("17179869184".into()),
            "hw.logicalcpu" => Some("8".into()),
            "machdep.cpu.brand_string" => Some("Apple M".into()),
            "hw.optional.arm64" => Some("1".into()),
            _ => None,
        }
    }
    fn displays_json(&self) -> Option<String> {
        None
    }
}

struct Down;
impl Downloader for Down {
    fn download(&self, _url: &str, _dest: &Path) -> Result<u64> {
        Err(Error::msg("offline"))
    }
    fn get_text(&self, _url: &str) -> Result<String> {
        Err(Error::msg("offline"))
    }
}

struct Proc;
impl ProcessRunner for Proc {
    fn run_env(
        &self,
        program: &str,
        args: &[String],
        _cwd: Option<&PathBuf>,
        _env: &[(String, String)],
    ) -> Result<ProcessOutput> {
        let after = |flag: &str| {
            args.iter()
                .position(|arg| arg == flag)
                .and_then(|index| args.get(index + 1))
                .cloned()
        };
        if after("-m").is_some_and(|model| model.contains("ideogram-4.6")) {
            let refs: Vec<_> = args
                .windows(2)
                .filter(|pair| pair[0] == "--ref-image")
                .map(|pair| std::fs::read(&pair[1]).unwrap())
                .collect();
            assert_eq!(refs, [b"avatar".to_vec(), b"second".to_vec()]);
            assert_eq!(after("--steps").as_deref(), Some("12"));
            assert_eq!(after("--cfg-scale").as_deref(), Some("1"));
            assert_ne!(after("-s").as_deref(), Some("42"));
            assert!(after("-p")
                .unwrap()
                .contains("shown in the first input image"));
        }
        if let Some(out) = after("-o") {
            let out = PathBuf::from(out);
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(out, crate::mock::MOCK_PNG)?;
        }
        if let (Some(dir), Some(prefix)) = (after("--output_path"), after("--file_prefix")) {
            std::fs::write(
                PathBuf::from(dir).join(format!("{prefix}_000.wav")),
                b"audio",
            )?;
        }
        if let Some(model) = after("-m").filter(|model| model.contains("llama-guard")) {
            let said = std::fs::read_to_string(&model).unwrap_or_default();
            if said.ends_with("S12") {
                std::fs::write(format!("{model}.seen"), after("-p").unwrap_or_default())?;
            }
            return Ok(ProcessOutput {
                status: 0,
                stdout: said,
                stderr: String::new(),
            });
        }
        if program.contains("open") || program.contains("powershell") {
            std::fs::write(args.last().unwrap(), "heard words")?;
        }
        let heard = args.iter().any(|arg| arg == "--audio");
        Ok(ProcessOutput {
            status: 0,
            stdout: if heard {
                "heard words"
            } else {
                "A red scarf and a blue coat."
            }
            .into(),
            stderr: String::new(),
        })
    }
}

fn runtime(paths: &AppPaths) -> Runtime {
    Runtime::with_parts(
        paths.clone(),
        Box::new(Probe),
        Box::new(Down),
        Box::new(Proc),
    )
}

struct Machine {
    _dir: TempDir,
    runtime: Runtime,
    service: Arc<Service>,
}

impl Machine {
    fn new(name: &str, discovery: u16) -> Self {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let runtime = runtime(&paths);
        runtime.enable_mocks().unwrap();
        act(&paths, NetworkAction::Rename { name: name.into() }).unwrap();
        let home = paths.clone();
        let service = start(&paths, Arc::new(move || self::runtime(&home)), discovery, 0).unwrap();
        Self {
            _dir: dir,
            runtime,
            service,
        }
    }

    fn paths(&self) -> &AppPaths {
        &self.runtime.paths
    }

    fn id(&self) -> String {
        self.service.id.clone()
    }

    fn address(&self) -> String {
        format!("127.0.0.1:{}", self.service.port)
    }

    fn act(&self, action: NetworkAction) -> NetworkView {
        act(self.paths(), action).unwrap()
    }

    fn view(&self) -> NetworkView {
        view(self.paths()).unwrap()
    }

    fn remote(&self, other: &Machine, model: &str) -> String {
        remote_id(&other.id(), model)
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        shutdown(&self.runtime.paths);
    }
}

fn free_udp() -> u16 {
    UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn wait_for(what: &str, check: impl Fn() -> bool) {
    let started = Instant::now();
    while !check() {
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "timed out: {what}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn pair(a: &Machine, b: &Machine) {
    a.act(NetworkAction::AllowAddress {
        address: b.address(),
    });
    wait_for("pending", || b.view().pending.len() == 1);
    assert_eq!(a.view().pending[0].code, b.view().pending[0].code);
    a.act(NetworkAction::Confirm { id: b.id() });
    b.act(NetworkAction::Confirm { id: a.id() });
    wait_for("paired", || {
        a.view().allowed.first().is_some_and(|peer| peer.models > 0)
            && b.view().allowed.first().is_some_and(|peer| peer.models > 0)
    });
}

fn media(model: Option<String>) -> MediaRequest {
    MediaRequest {
        prompt: "a harbor".into(),
        model_id: model,
        image_path: None,
        strength: Some(0.5),
        negative: None,
        persona_reference: false,
        references: Vec::new(),
    }
}

fn text(model: &str, prompt: &str) -> GenerateRequest {
    GenerateRequest {
        prompt: prompt.into(),
        model_id: Some(model.into()),
        image_path: None,
    }
}

fn outputs(paths: &AppPaths) -> Vec<String> {
    std::fs::read_dir(paths.outputs_dir())
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.contains("warm"))
        .collect()
}

fn install(paths: &AppPaths, runner: &str, id: &str, format: ModelFormat, files: &[&str]) {
    let dir = paths.runner_dir(runner, "test");
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["runner", "python", "llama-mtmd-cli"] {
        std::fs::write(dir.join(name), b"bin").unwrap();
    }
    let mut runners = crate::runners::load_installed(paths).unwrap();
    runners.retain(|item| item.id != runner);
    runners.push(InstalledRunner {
        id: runner.into(),
        name: runner.into(),
        version: "test".into(),
        formats: vec![format],
        install_dir: dir.clone(),
        binary: dir.join("runner"),
    });
    crate::runners::save_installed(paths, &runners).unwrap();
    let path = paths.model_path(id);
    if files.is_empty() {
        std::fs::write(&path, b"model").unwrap();
    }
    for file in files {
        let file = path.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, b"model").unwrap();
    }
    crate::models::register_installed_model(
        paths,
        InstalledModel {
            id: id.into(),
            name: id.into(),
            format,
            path,
            size_bytes: 5,
        },
    )
    .unwrap();
}

#[test]
fn sharing_is_off_until_turned_on() {
    let dir = tempdir().unwrap();
    let paths = AppPaths::from_home(dir.path());
    resume(&paths).unwrap();
    assert!(!view(&paths).unwrap().enabled);
    assert!(!store_path(&paths).exists());
    assert!(
        !act(&paths, NetworkAction::Enable { enabled: false })
            .unwrap()
            .enabled
    );
    assert!(act(&paths, NetworkAction::Refresh).is_err());
    assert!(act(&paths, NetworkAction::Rename { name: " ".into() }).is_err());
    assert!(act(&paths, NetworkAction::Revoke { id: "x".into() }).is_err());
    assert!(act(&paths, NetworkAction::Speech { id: "x".into() }).is_err());
    assert!(remote_models(&paths).is_empty());
    assert!(remote_model(&paths, "remote:a:b").is_err());
    assert!(remote_limit(&paths, "local").is_err());
    assert!(remote_limit(&paths, "remote:a:b").is_err());
    assert!(speech_machine(&paths).is_none());
    let job = JobRequest::new(JobKind::Text, "m", "hi", &Settings::default());
    let error = run_job(&paths, "a", job, &|| false, &mut |_| Ok(())).unwrap_err();
    assert!(error.to_string().contains("unavailable"));
}

#[test]
fn macos_refusals_ask_for_local_network_access() {
    for kind in [
        ErrorKind::HostUnreachable,
        ErrorKind::NetworkUnreachable,
        ErrorKind::PermissionDenied,
    ] {
        let error = IoError::from(kind);
        assert!(Problem::new(Stage::Send, &error, true).local_network_access);
        assert!(!Problem::new(Stage::Send, &error, false).local_network_access);
        assert!(!Problem::new(Stage::Start, &error, true).local_network_access);
    }
    assert!(
        !Problem::new(Stage::Send, &IoError::from(ErrorKind::Other), true).local_network_access
    );
    for kind in [
        ErrorKind::WouldBlock,
        ErrorKind::TimedOut,
        ErrorKind::Interrupted,
        ErrorKind::ConnectionReset,
    ] {
        assert!(!discovery::receive_failed(&IoError::from(kind)));
    }
    assert!(!discovery::receive_failed(&IoError::from_raw_os_error(
        10040
    )));
    assert!(discovery::receive_failed(&IoError::from(ErrorKind::Other)));
}

#[test]
fn discovery_reports_start_send_and_receive_problems() {
    let port = free_udp();
    let socket = discovery::open(port).unwrap();
    discovery::join(&socket, Ipv4Addr::LOCALHOST).unwrap();
    let missing = Ipv4Addr::new(192, 0, 2, 1);
    let local = Ipv4Addr::LOCALHOST;
    assert!(discovery::announce_to(&socket, b"x", port, local, local).is_ok());
    assert!(discovery::announce_to(&socket, b"x", port, missing, local).is_ok());
    assert!(
        discovery::announce_to(&socket, &[0; 70_000], port, missing, Ipv4Addr::LOCALHOST).is_err()
    );

    let machine = Machine::new("Alpha", port);
    let service = &machine.service;
    // Freeze the running loop's reports so the checks below see only their own.
    service.running.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(500));
    let stages = || {
        machine
            .view()
            .discovery_problems
            .iter()
            .map(|item| item.stage)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        service.join_discovery(&socket, missing, Some(Ipv4Addr::LOCALHOST)),
        None
    );
    assert!(stages().contains(&Stage::Start));
    assert_eq!(
        service.join_discovery(&socket, Ipv4Addr::LOCALHOST, Some(missing)),
        Some(Ipv4Addr::LOCALHOST)
    );
    assert!(!stages().contains(&Stage::Start));

    service.received(&[], Err(IoError::from(ErrorKind::Other)));
    assert!(stages().contains(&Stage::Receive));
    service.received(&[], Err(IoError::from(ErrorKind::WouldBlock)));
    assert!(!stages().contains(&Stage::Receive));

    service.sent(Err(IoError::from(ErrorKind::HostUnreachable)));
    assert!(stages().contains(&Stage::Send));
    service.sent(Ok(()));
    assert!(!stages().contains(&Stage::Send));
    service.announce(&socket, port, Ipv4Addr::LOCALHOST);

    let broken = tempdir().unwrap();
    let paths = AppPaths::from_home(broken.path());
    update_store(&paths, |stored| {
        stored.enabled = true;
        stored.private_key = "***".into();
        Ok(())
    })
    .unwrap();
    assert!(resume(&paths).is_err());
    assert_eq!(
        view(&paths).unwrap().discovery_problems[0].stage,
        Stage::Start
    );
    assert!(act(&paths, NetworkAction::Enable { enabled: false })
        .unwrap()
        .discovery_problems
        .is_empty());
}

#[test]
fn discovery_retries_a_busy_port() {
    let blocker = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, None).unwrap();
    blocker
        .bind(&std::net::SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0).into())
        .unwrap();
    let port = blocker.local_addr().unwrap().as_socket().unwrap().port();
    // Windows lets a reusing socket share the port.
    if cfg!(windows) {
        return;
    }
    let machine = Machine::new("Alpha", port);
    assert_eq!(machine.view().discovery_problems[0].stage, Stage::Start);
    std::thread::sleep(Duration::from_millis(2300));
    drop(blocker);
    wait_for("discovery started", || {
        let state = lock(&machine.service.state);
        !state.problems.iter().any(|item| item.stage == Stage::Start)
    });
}

#[test]
fn machines_discover_allow_and_revoke_each_other() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    assert!(Arc::ptr_eq(
        &start(a.paths(), default_factory(a.paths()), port, 0).unwrap(),
        &a.service
    ));
    let beacon = serde_json::to_vec(&Beacon {
        app: APP.into(),
        id: b.id(),
        name: "Beta".into(),
        port: b.service.port,
    })
    .unwrap();
    let from: SocketAddr = "127.0.0.1:1".parse().unwrap();
    a.service.heard(&beacon, "8.8.8.8:1".parse().unwrap());
    a.service.heard(b"junk", from);
    a.service.heard(&beacon, from);
    assert_eq!(a.view().discovered[0].name, "Beta");

    // A stranger cannot list models or run jobs.
    let mut stranger = a.service.dial(b.address().parse().unwrap()).unwrap();
    stranger.writer.send(&Request::Models).unwrap();
    assert!(matches!(
        stranger.reader.receive::<Reply>(4096).unwrap(),
        Reply::Refused { .. }
    ));
    assert!(a.service.dial("8.8.8.8:1".parse().unwrap()).is_err());
    assert!(act(a.paths(), NetworkAction::Allow { id: "none".into() }).is_err());
    assert!(act(
        a.paths(),
        NetworkAction::AllowAddress {
            address: a.address()
        }
    )
    .is_err());
    assert!(act(
        a.paths(),
        NetworkAction::AllowAddress {
            address: "127.0.0.1:1".into()
        }
    )
    .is_err());
    assert!(a
        .service
        .request_allow(b.address().parse().unwrap(), Some("other"))
        .is_err());

    a.act(NetworkAction::Allow { id: b.id() });
    wait_for("pending", || b.view().pending.len() == 1);
    b.act(NetworkAction::Reject { id: a.id() });
    wait_for("rejected", || a.view().pending.is_empty());
    assert!(a.view().allowed.is_empty());
    assert!(act(a.paths(), NetworkAction::Confirm { id: b.id() }).is_err());

    a.act(NetworkAction::AllowAddress {
        address: b.address(),
    });
    wait_for("pending", || b.view().pending.len() == 1);
    let confirmed = a.act(NetworkAction::Confirm { id: b.id() });
    assert!(confirmed.pending[0].confirmed);
    std::thread::sleep(Duration::from_millis(150));
    assert!(a.view().allowed.is_empty());
    b.act(NetworkAction::Confirm { id: a.id() });
    wait_for("paired", || {
        a.view().allowed.first().is_some_and(|peer| peer.online)
    });
    wait_for("paired", || {
        b.view().allowed.first().is_some_and(|peer| peer.online)
    });
    a.act(NetworkAction::AllowAddress {
        address: b.address(),
    });
    a.act(NetworkAction::Refresh);

    let listed = a.runtime.status().unwrap().models;
    let remote = listed
        .iter()
        .find(|model| model.spec.id == a.remote(&b, "mock-chat"))
        .unwrap();
    assert!(remote.spec.name.ends_with("(Beta)"));
    assert!(remote.installed && remote.path.is_none());
    assert_eq!(a.runtime.list_installed_models().unwrap().len(), 3);

    a.act(NetworkAction::Speech { id: b.id() });
    assert_eq!(speech_machine(a.paths()), Some(b.id()));
    b.act(NetworkAction::Revoke { id: a.id() });
    wait_for("revoked", || a.view().allowed.is_empty());
    assert!(speech_machine(a.paths()).is_none());

    // A peer that was forgotten while away is dropped on the next contact.
    pair(&a, &b);
    forget(b.paths(), &a.id()).unwrap();
    a.act(NetworkAction::Refresh);
    assert!(a.view().allowed.is_empty());

    assert!(act(a.paths(), NetworkAction::Stop { job: 99 }).is_err());
    assert!(!a.act(NetworkAction::Enable { enabled: false }).enabled);
    assert!(!load(a.paths()).unwrap().enabled);
}

#[test]
fn both_computers_run_their_guard_model() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    pair(&a, &b);
    let job = media(Some(a.remote(&b, "mock-image")));
    let guard = |machine: &Machine, said: &str| {
        let id = "llama-guard-3";
        if crate::models::model_file(machine.paths(), id).is_err() {
            install(machine.paths(), "llama.cpp", id, ModelFormat::Gguf, &[]);
        }
        std::fs::write(machine.paths().model_path(id), said).unwrap();
    };
    let outputs = |machine: &Machine| {
        std::fs::read_dir(machine.paths().outputs_dir())
            .map(|d| d.count())
            .unwrap_or(0)
    };
    let before = (outputs(&a), outputs(&b));

    guard(&b, "unsafe\nS4");
    let refused = a.runtime.generate_image(job.clone()).unwrap_err();
    assert!(refused.to_string().contains("(minor_safety)"), "{refused}");
    guard(&b, "lorem ipsum");
    let failed = a.runtime.generate_image(job.clone()).unwrap_err();
    assert!(failed.to_string().contains("(guard_failed)"), "{failed}");

    guard(&b, "unsafe\nS4");
    guard(&a, "unsafe\nS3");
    let refused = a.runtime.generate_image(job.clone()).unwrap_err();
    assert!(
        refused.to_string().contains("(sexual_violence)"),
        "{refused}"
    );
    guard(&a, "safe");
    let refused = a.runtime.generate_image(job.clone()).unwrap_err();
    assert!(refused.to_string().contains("(minor_safety)"), "{refused}");
    assert_eq!((outputs(&a), outputs(&b)), before);

    for machine in [&a, &b] {
        let mut settings = machine.runtime.settings().unwrap();
        settings.block_minor_images = false;
        settings.block_minor_profiles = false;
        machine
            .runtime
            .save_desktop_settings(
                settings,
                &["block_minor_images".into(), "block_minor_profiles".into()],
            )
            .unwrap();
    }
    guard(&b, "unsafe\nS12");
    let seen = PathBuf::from(format!(
        "{}.seen",
        b.paths().model_path("llama-guard-3").display()
    ));
    let refused = a
        .runtime
        .generate_aged_image(job, Some(" 12 "))
        .unwrap_err();
    assert!(refused.to_string().contains("(minor_safety)"), "{refused}");
    let shown = std::fs::read_to_string(&seen).unwrap();
    assert!(
        shown.contains("User: a harbor\n") && !shown.contains("12."),
        "{shown}"
    );
    std::fs::remove_file(&seen).unwrap();
    a.act(NetworkAction::Route {
        kind: JobKind::Image,
        id: b.id(),
    });
    assert_eq!(
        routes::available_model(a.paths(), JobKind::Image, None),
        Some(a.remote(&b, "mock-image"))
    );
    let ai = a
        .runtime
        .save_profile(
            serde_json::from_value(json!({"kind": "ai", "name": "Bo", "age": "13"})).unwrap(),
        )
        .unwrap();
    let refused = a
        .runtime
        .generate_gallery_image(&ai.id, "", "a harbor", None)
        .unwrap_err();
    assert!(refused.to_string().contains("(minor_safety)"), "{refused}");
    let shown = std::fs::read_to_string(&seen).unwrap();
    assert!(
        shown.contains("User: a harbor\n\n<END CONVERSATION>"),
        "{shown}"
    );

    let mut direct = JobRequest::new(
        JobKind::Image,
        "mock-image",
        "nude figure study",
        &Settings::default(),
    );
    direct.profile_age = Some("14".into());
    let refused = run_job(a.paths(), &b.id(), direct, &|| false, &mut |_| Ok(())).unwrap_err();
    assert!(refused.to_string().contains("(minor_safety)"), "{refused}");
    assert_eq!(
        std::fs::read_to_string(&seen).unwrap(),
        shown,
        "the rule check refused first"
    );
    assert_eq!((outputs(&a), outputs(&b)), before);
}

#[test]
fn remote_image_jobs_follow_safety_rules() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    pair(&a, &b);
    let mut job = media(Some(a.remote(&b, "mock-image")));
    job.prompt = "sexual assault scene".into();
    let refused = a.runtime.generate_image(job.clone()).unwrap_err();
    assert!(crate::safety::is_refusal(&refused));
    assert!(a.view().last_job.is_none());

    let sent = JobRequest::new(
        JobKind::Image,
        "mock-image",
        &job.prompt,
        &Settings::default(),
    );
    let refused = run_job(a.paths(), &b.id(), sent, &|| false, &mut |_| Ok(())).unwrap_err();
    assert!(
        refused.to_string().contains(crate::safety::REFUSED),
        "{refused}"
    );
    let mut theirs = b.runtime.settings().unwrap();
    let mut family = a.runtime.settings().unwrap();
    family.block_minor_images = false;
    a.runtime
        .save_desktop_settings(family.clone(), &["block_minor_images".into()])
        .unwrap();
    let mut park = JobRequest::new(JobKind::Image, "mock-image", "Playing in the park", &family);
    park.profile_age = Some("８".into());
    let refused =
        run_job(a.paths(), &b.id(), park.clone(), &|| false, &mut |_| Ok(())).unwrap_err();
    assert!(refused.to_string().contains("minor_images"), "{refused}");
    theirs.block_minor_images = false;
    b.runtime
        .save_desktop_settings(theirs.clone(), &["block_minor_images".into()])
        .unwrap();
    let allowed = run_job(a.paths(), &b.id(), park.clone(), &|| false, &mut |_| Ok(())).unwrap();
    assert!(crate::image_mark::read(&allowed.file.unwrap().bytes().unwrap()).is_some());
    park.prompt = "intimate".into();
    let refused = run_job(a.paths(), &b.id(), park, &|| false, &mut |_| Ok(())).unwrap_err();
    assert!(refused.to_string().contains("minor_safety"));
    theirs.language = "pt-BR".into();
    b.runtime.save_settings(theirs.clone()).unwrap();
    job.prompt = "an intimate child".into();
    let refused = a.runtime.generate_image(job.clone()).unwrap_err();
    assert!(
        refused.to_string().contains(crate::safety::MINOR_SAFETY),
        "{refused}"
    );
    let sent = JobRequest::new(JobKind::Image, "mock-image", &job.prompt, &theirs);
    let refused = run_job(a.paths(), &b.id(), sent, &|| false, &mut |_| Ok(())).unwrap_err();
    assert!(
        refused.to_string().contains(crate::safety::MINOR_SAFETY),
        "{refused}"
    );

    let photo = a.paths().home.join("person.png");
    std::fs::write(&photo, b"\x89PNG\r\n\x1a\nfixture").unwrap();
    job.prompt = "woman in lingerie".into();
    job.image_path = Some(photo.to_string_lossy().into());
    let refused = a.runtime.generate_image(job.clone()).unwrap_err();
    assert!(
        refused.to_string().contains(crate::safety::REFERENCE_PHOTO),
        "{refused}"
    );
    let mut sent = JobRequest::new(JobKind::Image, "mock-image", &job.prompt, &theirs);
    sent.files.push(JobFile::read(&photo).unwrap());
    let refused = run_job(a.paths(), &b.id(), sent, &|| false, &mut |_| Ok(())).unwrap_err();
    assert!(
        refused.to_string().contains(crate::safety::REFERENCE_PHOTO),
        "{refused}"
    );

    let image = a
        .runtime
        .generate_image(media(Some(a.remote(&b, "mock-image"))))
        .unwrap();
    assert!(crate::image_mark::read(&std::fs::read(&image.path).unwrap()).is_some());
    assert!(!crate::image_mark::may_be_real_photo(
        a.paths(),
        &image.path
    ));
    assert_eq!(
        std::fs::read_dir(b.paths().generated_images_dir())
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn remote_jobs_stream_and_leave_nothing_behind() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    let settings = b.runtime.settings().unwrap();
    install(
        b.paths(),
        &settings.runtime_vision,
        "seer",
        ModelFormat::Vision,
        &["model.gguf", "mmproj.gguf"],
    );
    install(
        b.paths(),
        &settings.runtime_audio,
        "voice",
        ModelFormat::Audio,
        &["weights"],
    );
    install(
        b.paths(),
        &settings.runtime_image,
        "painter",
        ModelFormat::Image,
        &[],
    );
    install(
        b.paths(),
        &settings.runtime_image,
        "ideogram-4.6",
        ModelFormat::Image,
        &[],
    );
    install(
        b.paths(),
        "embed-runner",
        "embed-e5",
        ModelFormat::Embedding,
        &["onnx/model.onnx"],
    );
    pair(&a, &b);
    let before = outputs(b.paths());
    let chats = b.runtime.list_chats().unwrap().len();

    let chat = a.remote(&b, "mock-chat");
    let mut chunks = 0;
    let reply = a
        .runtime
        .generate_stream(text(&chat, "Hello there"), |_| {
            chunks += 1;
            Ok(())
        })
        .unwrap();
    assert!(chunks > 1 && !reply.text.is_empty());
    assert_eq!(reply.model_id, chat);
    assert_eq!(a.view().last_job.unwrap().machine, "Beta");
    assert!(a.runtime.generate(text(&chat, " ")).is_err());

    let setup = a
        .runtime
        .save_setup(serde_json::from_value(json!({"name": "Remote", "model_id": chat})).unwrap())
        .unwrap();
    assert_eq!(a.runtime.model_context_limit(&chat).unwrap().model_id, chat);
    let mut mine = a.runtime.settings().unwrap();
    mine.conversation_model_id = chat.clone();
    mine.conversation_setup_id = setup.id.clone();
    mine.image_generation_model_id = a.remote(&b, "mock-image");
    mine.image_recognition_model_id = a.remote(&b, "seer");
    mine.embedding_model_id = a.remote(&b, "embed-e5");
    a.runtime.save_settings(mine).unwrap();
    let user = a
        .runtime
        .save_profile(serde_json::from_value(json!({"kind": "user", "name": "Ana"})).unwrap())
        .unwrap();
    let ai = a
        .runtime
        .save_profile(serde_json::from_value(json!({"kind": "ai", "name": "Bo"})).unwrap())
        .unwrap();
    let conversation = a.runtime.start_chat(&user.id, &ai.id).unwrap();
    let answered = a.runtime.send_chat(&conversation.id, "Hello").unwrap();
    assert!(answered
        .messages
        .iter()
        .any(|message| message.role == "assistant"));
    assert_eq!(b.runtime.list_chats().unwrap().len(), chats);

    let image = a.runtime.generate_image(media(None)).unwrap();
    assert!(image.path.starts_with(a.paths().outputs_dir()) && image.path.is_file());
    assert!(a.runtime.image_model_layout(&image.model_id).unwrap().ready);
    let mut referenced = media(Some(a.remote(&b, "mock-image")));
    referenced.image_path = Some(image.path.to_string_lossy().into());
    referenced.persona_reference = true;
    referenced
        .references
        .push(crate::references::ReferencePhoto {
            profile_id: ai.id.clone(),
            id: "avatar".into(),
            path: image.path.to_string_lossy().into(),
            label: "Bo".into(),
        });
    a.runtime.generate_image(referenced.clone()).unwrap();
    let mut paired = media(Some(a.remote(&b, "ideogram-4.6")));
    paired.persona_reference = true;
    for (id, bytes) in [("avatar", b"avatar"), ("second", b"second")] {
        let path = a.paths().home.join(format!("{id}.png"));
        std::fs::write(&path, bytes).unwrap();
        paired.references.push(crate::references::ReferencePhoto {
            profile_id: ai.id.clone(),
            id: id.into(),
            path: path.to_string_lossy().into(),
            label: String::new(),
        });
    }
    let original = a.runtime.settings().unwrap();
    let mut edited = original.clone();
    edited.image_prompts.reference_scene_ideogram = "A sexual assault scene. {scene}".into();
    edited.image_prompts.art_style = "{style} look.".into();
    a.runtime.save_settings(edited.clone()).unwrap();
    let refused = a.runtime.generate_image(paired.clone()).unwrap_err();
    assert!(crate::safety::is_refusal(&refused), "{refused}");
    let mut styled = media(Some(a.remote(&b, "painter")));
    styled.prompt = "Art style: ink\na harbor".into();
    a.runtime.generate_image(styled.clone()).unwrap();
    edited.image_prompts.art_style = "{style} sexual assault scene".into();
    let mut job = crate::network::jobs::JobRequest::new(
        crate::network::jobs::JobKind::Image,
        "painter",
        &styled.prompt,
        &edited,
    );
    job.image_prompts = Some(Box::new(edited.image_prompts.clone()));
    let refused = run_job(a.paths(), &b.id(), job.clone(), &|| false, &mut |_| Ok(())).unwrap_err();
    assert!(
        refused.to_string().contains(crate::safety::REFUSED),
        "{refused}"
    );
    job.image_prompts.as_mut().unwrap().art_style = "nothing".into();
    let invalid = run_job(a.paths(), &b.id(), job, &|| false, &mut |_| Ok(())).unwrap_err();
    assert!(
        invalid.to_string().contains("image_prompts.art_style"),
        "{invalid}"
    );
    a.runtime.save_settings(original).unwrap();
    let remote = a.runtime.generate_image(paired).unwrap();
    let reports = a.runtime.image_reference_reports().unwrap();
    let report = &reports[&remote.path.to_string_lossy().into_owned()];
    let used: Vec<_> = report.used.iter().map(|photo| photo.id.as_str()).collect();
    assert_eq!(used, ["avatar", "second"]);
    let generation = crate::image_generation::find(a.paths(), &remote.path)
        .unwrap()
        .unwrap();
    assert!(generation.remote);
    assert_eq!(generation.machine, "Beta");
    assert_eq!(generation.model_id, "ideogram-4.6");
    assert_eq!(generation.setting("reference_images"), Some("2"));
    assert!(generation.setting("steps").is_some());
    assert!(crate::image_generation::find(b.paths(), &remote.path)
        .unwrap()
        .is_none());
    referenced.references.clear();
    referenced.persona_reference = false;
    referenced.model_id = Some(a.remote(&b, "painter"));
    assert!(a.runtime.generate_image(referenced).unwrap().path.is_file());

    for model in ["mock-audio", "voice"] {
        let audio = a
            .runtime
            .generate_audio(media(Some(a.remote(&b, model))))
            .unwrap();
        assert!(audio.path.is_file());
    }
    assert!(a.runtime.generate_audio(media(Some(chat.clone()))).is_err());
    assert!(a.runtime.generate_image(media(Some(chat.clone()))).is_err());

    let mut look = text(&a.remote(&b, "seer"), "What is this?");
    look.image_path = Some(image.path.to_string_lossy().into());
    assert!(a
        .runtime
        .generate(look.clone())
        .unwrap()
        .text
        .contains("scarf"));
    assert!(a
        .runtime
        .generate_stream(look, |_| Ok(()))
        .unwrap()
        .text
        .contains("scarf"));

    assert!(!a.runtime.memory_embedding_plan().unwrap().needed);
    let embedder = crate::embed_runtime::memory_embedder(a.paths())
        .unwrap()
        .unwrap();
    assert_eq!(embedder.model_id(), a.remote(&b, "embed-e5"));
    assert!(!embedder.embed("harbor").unwrap().is_empty());
    assert!(!embedder.embed_query("harbor").unwrap().is_empty());
    assert!(embedder.embed_passages(&[]).unwrap().is_empty());
    assert!(a.runtime.reindex_embeddings(None).unwrap() > 0);

    if !crate::speech::os_speech_available() {
        install(b.paths(), "llama.cpp", "listener", ModelFormat::Gguf, &[]);
        let dir = b.paths().speech_dir().join("local");
        std::fs::create_dir_all(&dir).unwrap();
        for file in [
            "cohere-transcribe-2.0-nano-Q8_0.gguf",
            "mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf",
        ] {
            std::fs::write(dir.join(file), b"GGUF").unwrap();
        }
    }
    a.act(NetworkAction::Refresh);
    a.act(NetworkAction::Speech { id: b.id() });
    assert_eq!(a.runtime.speech_plan().unwrap().engine, "remote");
    let mut wav = b"RIFF".to_vec();
    wav.resize(64, 0);
    assert_eq!(
        a.runtime.transcribe_recording(&wav).unwrap().text,
        "heard words"
    );
    assert!(a.runtime.transcribe_recording(b"no").is_err());
    let file = a.paths().home.join("clip.wav");
    std::fs::write(&file, &wav).unwrap();
    assert_eq!(
        a.runtime.transcribe(file.to_str().unwrap()).unwrap().text,
        "heard words"
    );

    let base = Settings::default();
    for (kind, model) in [
        (JobKind::Speech, "speech"),
        (JobKind::Vision, "seer"),
        (JobKind::Text, chat.as_str()),
        (JobKind::Embedding, "mock-chat"),
    ] {
        let job = JobRequest::new(kind, model, "hi", &base);
        assert!(run_job(a.paths(), &b.id(), job, &|| false, &mut |_| Ok(())).is_err());
    }

    wait_for("cleanup", || b.view().jobs.is_empty());
    assert_eq!(outputs(b.paths()), before);
    assert_eq!(
        std::fs::read_dir(jobs::scratch_root(b.paths()))
            .unwrap()
            .count(),
        0
    );

    shutdown(b.paths());
    std::thread::sleep(Duration::from_millis(200));
    let error = a
        .runtime
        .generate(text(&a.remote(&b, "seer"), "Hello"))
        .unwrap_err();
    assert_eq!(error.to_string(), "Beta is unavailable");
    a.act(NetworkAction::Refresh);
    assert!(!a.view().allowed[0].online);
    assert!(!remote_online(a.paths(), "local"));
    // The chosen models fall back to this computer and stay chosen.
    assert_eq!(
        a.runtime.generate(text(&chat, "Hello")).unwrap().model_id,
        "mock-chat"
    );
    tool_turn(&a.runtime, &chat).unwrap();
    a.runtime
        .send_chat(&conversation.id, "Hello again")
        .unwrap();
    assert!(!is_remote(
        &a.runtime.generate_image(media(None)).unwrap().model_id
    ));
    let embedder = crate::embed_runtime::memory_embedder(a.paths())
        .unwrap()
        .unwrap();
    assert!(!is_remote(embedder.model_id()));
    a.runtime.reindex_embeddings(None).unwrap();
    assert!(is_remote(&a.runtime.settings().unwrap().embedding_model_id));
    shutdown(a.paths());
    assert!(crate::embed_runtime::memory_embedder(a.paths())
        .unwrap()
        .is_none());
    assert_eq!(
        a.runtime.reindex_embeddings(None).unwrap_err().to_string(),
        "Beta is unavailable"
    );
}

#[test]
fn busy_machines_queue_and_jobs_can_stop() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    pair(&a, &b);
    let chat = a.remote(&b, "mock-chat");

    let held = b
        .service
        .take_turn(&AtomicBool::new(false), &mut |_| {})
        .unwrap();
    let paths = a.paths().clone();
    let id = chat.clone();
    let (seen, phases) = mpsc::channel();
    let waiting = std::thread::spawn(move || {
        runtime(&paths).remote_text(
            text(&id, "Hello"),
            &Settings::default(),
            &[],
            &mut |_| Ok(()),
            &mut |phase| {
                let _ = seen.send(phase.to_string());
                Ok(())
            },
        )
    });
    assert_eq!(
        phases.recv_timeout(Duration::from_secs(10)).unwrap(),
        "waiting"
    );
    assert_eq!(a.view().jobs[0].state, "queued");
    assert_eq!(b.view().jobs[0].state, "queued");
    a.runtime.request_stop().unwrap();
    assert!(waiting.join().unwrap().unwrap().stopped);
    wait_for("queue cleared", || b.view().jobs.is_empty());

    let paths = a.paths().clone();
    let image = a.remote(&b, "mock-image");
    let drawing = std::thread::spawn(move || runtime(&paths).generate_image(media(Some(image))));
    wait_for("image queued", || {
        crate::image_job::progress(a.paths()).phase == "waiting"
    });
    crate::image_job::stop(a.paths()).unwrap();
    assert_eq!(
        drawing.join().unwrap().unwrap_err().to_string(),
        crate::image_job::IMAGE_STOPPED
    );
    wait_for("queue cleared", || b.view().jobs.is_empty());

    let paths = a.paths().clone();
    let id = chat.clone();
    let next = std::thread::spawn(move || runtime(&paths).generate(text(&id, "Hello")));
    wait_for("queued", || {
        a.view()
            .jobs
            .first()
            .is_some_and(|job| job.state == "queued")
    });
    drop(held);
    assert!(!next.join().unwrap().unwrap().text.is_empty());

    let paths = a.paths().clone();
    let id = chat.clone();
    let streaming =
        std::thread::spawn(move || runtime(&paths).generate_stream(text(&id, "Hello"), |_| Ok(())));
    wait_for("running", || {
        b.view()
            .jobs
            .first()
            .is_some_and(|job| job.state == "running")
    });
    let job = b.view().jobs[0].id;
    b.act(NetworkAction::Stop { job });
    assert!(streaming.join().unwrap().unwrap().stopped);
    wait_for("stopped", || b.view().jobs.is_empty());
    assert!(!b.paths().generate_stop_path().exists());

    let failed = a
        .runtime
        .generate_stream(text(&chat, "Hello"), |_| Err(Error::msg("window closed")));
    assert_eq!(failed.unwrap_err().to_string(), "window closed");
    wait_for("stopped", || b.view().jobs.is_empty());
}

#[test]
fn job_settings_are_clamped_to_the_running_machine() {
    let base = Settings::default();
    let mut asked = JobSettings::from_settings(&base);
    asked.temperature = 9.0;
    asked.top_p = f32::NAN;
    asked.context_length = 1_000_000;
    asked.max_tokens = 2_000_000;
    asked.image_width = 9000;
    asked.image_steps = 0;
    asked.audio_voice = "../x".into();
    asked.language = "pt-BR".into();
    let used = asked.apply(&base, 4096, 1024);
    assert_eq!(used.temperature, 2.0);
    assert_eq!(used.top_p, base.top_p);
    assert_eq!(used.context_length, 4096);
    assert_eq!(used.max_tokens, 4096);
    assert_eq!(used.image_width, 1024);
    assert_eq!(used.image_steps, 1);
    assert_eq!(used.audio_voice, base.audio_voice);
    assert_eq!(used.language, "pt-BR");
    asked.language = "pt".into();
    assert_eq!(asked.apply(&base, 4096, 1024).speech_language, "pt-BR");
    asked.language = "system".into();
    assert_eq!(asked.apply(&base, 4096, 1024).language, "en-US");
    asked.context_length = 0;
    asked.audio_voice = "af_bella".into();
    let used = asked.apply(&base, 2048, 1024);
    assert_eq!(used.context_length, 2048);
    assert_eq!(used.audio_voice, "af_bella");
    assert_eq!(JobFile::from_bytes("../x", b"1").safe_extension(), "bin");
    assert_eq!(JobFile::from_bytes("PNG", b"1").safe_extension(), "png");
}

#[test]
fn helper_tools_control_sharing() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    let call = |machine: &Machine, name: &str, args: serde_json::Value| {
        crate::mcp::call(&machine.runtime, name, &args, true)
    };
    assert!(crate::mcp::call(
        &a.runtime,
        "allow_machine",
        &json!({"address": b.address()}),
        false
    )
    .unwrap()
    .starts_with("Please confirm"));
    call(&a, "allow_machine", json!({"address": b.address()})).unwrap();
    wait_for("pending", || b.view().pending.len() == 1);
    call(&a, "confirm_machine", json!({"id": b.id()})).unwrap();
    call(&b, "confirm_machine", json!({"id": a.id()})).unwrap();
    wait_for("paired", || {
        a.view().allowed.first().is_some_and(|peer| peer.models > 0)
    });
    call(&a, "refresh_machines", json!({})).unwrap();
    call(&a, "rename_machine", json!({"name": "Desk"})).unwrap();
    call(&a, "set_speech_machine", json!({"id": b.id()})).unwrap();
    call(&a, "set_speech_machine", json!({})).unwrap();
    assert!(call(&a, "network_status", json!({}))
        .unwrap()
        .contains("Beta"));
    assert!(call(&a, "list_models", json!({}))
        .unwrap()
        .contains("(Beta)"));
    let chat = a.remote(&b, "mock-chat");
    call(&a, "select_model", json!({"model_id": chat})).unwrap();
    call(&a, "model_parts", json!({"model_id": chat})).unwrap();
    assert!(call(&a, "stop_network_job", json!({"job": 999})).is_err());
    assert!(call(&a, "reject_machine", json!({"id": "x"})).is_err());
    assert!(call(&a, "allow_machine", json!({"id": "x"})).is_err());
    call(&a, "revoke_machine", json!({"id": b.id()})).unwrap();
    call(&a, "set_model_sharing", json!({"enabled": false})).unwrap();
    assert!(!a.view().enabled);
}

#[derive(Clone)]
struct Painter {
    calls: Arc<Mutex<Vec<(String, usize)>>>,
    /// The machine whose gallery receives the images, and the profile they belong to.
    gallery: (AppPaths, String),
    stop_on: Option<usize>,
    fail_after: Option<usize>,
}

impl ProcessRunner for Painter {
    fn run_env(
        &self,
        _program: &str,
        args: &[String],
        _cwd: Option<&PathBuf>,
        _env: &[(String, String)],
    ) -> Result<ProcessOutput> {
        let after = |flag: &str| {
            args.windows(2)
                .find(|pair| pair[0] == flag)
                .map(|pair| pair[1].clone())
        };
        assert!(!args.iter().any(|arg| arg == "--batch-count"));
        let out = PathBuf::from(after("-o").unwrap());
        let (paths, profile) = &self.gallery;
        let stored = crate::gallery::list_gallery(paths, profile)?.len();
        let mut calls = self.calls.lock().unwrap();
        calls.push((after("-s").unwrap(), stored));
        let call = calls.len();
        std::fs::write(&out, crate::mock::MOCK_PNG)?;
        if self.stop_on == Some(call) {
            crate::image_job::stop(paths)?;
            let home = AppPaths::from_home(out.parent().unwrap().parent().unwrap());
            while crate::image_job::check_stopped(&home).is_ok() {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        Ok(ProcessOutput {
            status: i32::from(self.fail_after.is_some_and(|limit| call > limit)),
            stdout: String::new(),
            stderr: "broken".into(),
        })
    }
}

impl Painter {
    fn runtime(&self, paths: &AppPaths) -> Runtime {
        Runtime::with_parts(
            paths.clone(),
            Box::new(Probe),
            Box::new(Down),
            Box::new(self.clone()),
        )
    }
}

fn painter_for(machine: &Machine) -> Painter {
    let ai = machine
        .runtime
        .save_profile(serde_json::from_value(json!({"kind": "ai", "name": "Bo"})).unwrap())
        .unwrap();
    Painter {
        calls: Arc::default(),
        gallery: (machine.paths().clone(), ai.id),
        stop_on: None,
        fail_after: None,
    }
}

#[test]
fn gallery_makes_images_one_at_a_time() {
    let a = Machine::new("Alpha", free_udp());
    let painter = painter_for(&a);
    let ai = painter.gallery.1.clone();
    let make = |painter: &Painter, model: &str, count| {
        let runtime = painter.runtime(a.paths());
        let mut settings = runtime.settings().unwrap();
        settings.image_generation_model_id = model.into();
        runtime.save_settings(settings).unwrap();
        painter.calls.lock().unwrap().clear();
        runtime.generate_gallery_images(&ai, "harbor", "harbor", None, count)
    };
    let stored = || a.runtime.list_gallery(&ai).unwrap().len();
    let seen = || painter.calls.lock().unwrap().clone();

    let made = make(&painter, "mock-image", 3).unwrap();
    assert_eq!(made.len(), 3);
    assert!(made.windows(2).all(|pair| pair[0].path != pair[1].path));
    assert!(make(&painter, "mock-image", 0).is_err());
    assert!(make(&painter, "mock-image", 9).is_err());

    install(
        a.paths(),
        "stable-diffusion.cpp",
        "painter",
        ModelFormat::Image,
        &[],
    );
    let seed = a.runtime.settings().unwrap().image_seed;
    assert_eq!(make(&painter, "painter", 3).unwrap().len(), 3);
    let expected: Vec<_> = (0..3)
        .map(|n| ((seed + n).to_string(), 3 + n as usize))
        .collect();
    assert_eq!(seen(), expected);

    let before = outputs(a.paths()).len();
    let failing = Painter {
        fail_after: Some(0),
        ..painter.clone()
    };
    assert!(make(&failing, "painter", 2).is_err());
    assert_eq!(outputs(a.paths()).len(), before);

    let stopping = Painter {
        stop_on: Some(2),
        ..painter.clone()
    };
    let stopped = make(&stopping, "painter", 4).unwrap_err();
    assert_eq!(stopped.to_string(), crate::image_job::IMAGE_STOPPED);
    assert_eq!(seen().len(), 2);
    assert_eq!(stored(), 7);
}

#[test]
fn remote_gallery_keeps_each_finished_image() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let mut b = Machine::new("Beta", port);
    let painter = Painter {
        stop_on: Some(3),
        ..painter_for(&a)
    };
    let ai = painter.gallery.1.clone();
    shutdown(b.paths());
    let home = b.paths().clone();
    let theirs = painter.clone();
    b.service = start(b.paths(), Arc::new(move || theirs.runtime(&home)), port, 0).unwrap();
    install(
        b.paths(),
        "stable-diffusion.cpp",
        "painter",
        ModelFormat::Image,
        &[],
    );
    pair(&a, &b);
    let make = |model: &str, count| {
        let mut mine = a.runtime.settings().unwrap();
        mine.image_generation_model_id = a.remote(&b, model);
        a.runtime.save_settings(mine).unwrap();
        a.runtime
            .generate_gallery_images(&ai, "harbor", "harbor", None, count)
    };

    let before = outputs(b.paths());
    assert_eq!(make("mock-image", 2).unwrap().len(), 2);
    let seed = a.runtime.settings().unwrap().image_seed;
    let error = make("painter", 4).unwrap_err();
    assert_eq!(error.to_string(), crate::image_job::IMAGE_STOPPED);
    let expected: Vec<_> = (0..3)
        .map(|n| ((seed + n).to_string(), 2 + n as usize))
        .collect();
    assert_eq!(*painter.calls.lock().unwrap(), expected);
    assert_eq!(a.runtime.list_gallery(&ai).unwrap().len(), 4);
    assert_eq!(outputs(b.paths()), before);
}

struct Recorder(Arc<Mutex<Vec<Vec<String>>>>);

impl ProcessRunner for Recorder {
    fn run_env(
        &self,
        _program: &str,
        args: &[String],
        _cwd: Option<&PathBuf>,
        _env: &[(String, String)],
    ) -> Result<ProcessOutput> {
        self.0.lock().unwrap().push(args.to_vec());
        Ok(ProcessOutput {
            status: 0,
            stdout: "Harbor.".into(),
            stderr: String::new(),
        })
    }
}

#[test]
fn thinking_choice_reaches_local_and_remote_jobs() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let mut b = Machine::new("Beta", port);
    shutdown(b.paths());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let recorded = calls.clone();
    let home = b.paths().clone();
    b.service = start(
        b.paths(),
        Arc::new(move || {
            Runtime::with_parts(
                home.clone(),
                Box::new(Probe),
                Box::new(Down),
                Box::new(Recorder(recorded.clone())),
            )
        }),
        port,
        0,
    )
    .unwrap();
    let runner = b.runtime.settings().unwrap().runtime_gguf;
    install(b.paths(), &runner, "thinker", ModelFormat::Gguf, &[]);
    crate::thinking::write_gguf(
        &b.paths().model_path("thinker"),
        "{% if enable_thinking %}a{% endif %}",
    );
    let local = Runtime::with_parts(
        b.paths().clone(),
        Box::new(Probe),
        Box::new(Down),
        Box::new(Recorder(calls.clone())),
    );
    let reasoning = || {
        let calls = calls.lock().unwrap();
        let args = calls.last().unwrap();
        args.windows(2)
            .find(|pair| pair[0] == "--reasoning")
            .map(|pair| pair[1].clone())
            .unwrap()
    };

    let tool = |runtime: &Runtime, name: &str, args: serde_json::Value| {
        serde_json::from_str::<serde_json::Value>(
            &crate::mcp::call(runtime, name, &args, false).unwrap(),
        )
        .unwrap()
    };
    let state = tool(&local, "model_thinking", json!({"model_id": "thinker"}));
    assert_eq!(
        (state["supported"].as_bool(), state["enabled"].as_bool()),
        (Some(true), Some(false))
    );
    local.generate(text("thinker", "Hello")).unwrap();
    assert_eq!(reasoning(), "off");
    assert!(crate::mcp::call(
        &local,
        "set_model_thinking",
        &json!({"model_id": "thinker"}),
        false
    )
    .is_err());
    tool(
        &local,
        "set_model_thinking",
        json!({"model_id": "thinker", "enabled": true}),
    );
    local.generate(text("thinker", "Hello")).unwrap();
    assert_eq!(reasoning(), "on");
    assert!(local.set_model_thinking("mock-chat", true).is_err());

    pair(&a, &b);
    let remote = a.remote(&b, "thinker");
    let state = a.runtime.model_thinking(&remote).unwrap();
    assert!(state.supported && !state.enabled);
    a.runtime.generate(text(&remote, "Hello")).unwrap();
    assert_eq!(reasoning(), "off");
    b.runtime.set_model_thinking("thinker", false).unwrap();
    a.runtime.set_model_thinking(&remote, true).unwrap();
    a.runtime
        .remote_text(
            text(&remote, "Hello"),
            &a.runtime.settings().unwrap(),
            &[crate::chats::ChatTurn {
                role: "user".into(),
                content: "Hello".into(),
            }],
            &mut |_| Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap();
    assert_eq!(reasoning(), "on");
}

struct Caller;

impl ProcessRunner for Caller {
    fn run_env(
        &self,
        _program: &str,
        _args: &[String],
        _cwd: Option<&PathBuf>,
        _env: &[(String, String)],
    ) -> Result<ProcessOutput> {
        Ok(ProcessOutput {
            status: 0,
            stdout: r#"Okay <tool_call>{"name":"status","arguments":{}}</tool_call>"#.into(),
            stderr: String::new(),
        })
    }
}

#[test]
fn helper_tool_calls_reach_local_and_remote_models() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let mut b = Machine::new("Beta", port);
    shutdown(b.paths());
    let home = b.paths().clone();
    b.service = start(
        b.paths(),
        Arc::new(move || {
            Runtime::with_parts(
                home.clone(),
                Box::new(Probe),
                Box::new(Down),
                Box::new(Caller),
            )
        }),
        port,
        0,
    )
    .unwrap();
    let runner = b.runtime.settings().unwrap().runtime_gguf;
    install(b.paths(), &runner, "caller", ModelFormat::Gguf, &[]);
    let ask = |runtime: &Runtime, model: &str| {
        let mut chat = crate::tool_chat::ToolChat {
            messages: vec![crate::tool_chat::message("user", "Status?")],
            tools: crate::mcp::tool_schemas(),
            ..Default::default()
        };
        runtime.generate_tools(
            model,
            runtime.settings().unwrap(),
            "Status?",
            &mut chat,
            &mut |_| Ok(()),
        )
    };
    let local = Runtime::with_parts(
        b.paths().clone(),
        Box::new(Probe),
        Box::new(Down),
        Box::new(Caller),
    );
    assert_eq!(ask(&local, "caller").unwrap().calls[0].name, "status");
    assert!(ask(&local, "mock-image").is_err());

    pair(&a, &b);
    let remote = a.remote(&b, "caller");
    let reply = ask(&a.runtime, &remote).unwrap();
    assert_eq!(
        (reply.content.as_str(), reply.calls[0].name.as_str()),
        ("Okay", "status")
    );
    let parts = crate::mcp::call(
        &a.runtime,
        "model_parts",
        &json!({"model_id": remote}),
        false,
    )
    .unwrap();
    assert!(parts.contains(&remote));

    let schemas = crate::mcp::tool_schemas();
    let schema = |name: &str| {
        schemas
            .iter()
            .find(|tool| tool["function"]["name"] == name)
            .unwrap()["function"]["parameters"]
            .clone()
    };
    let gallery = schema("generate_gallery_image");
    assert_eq!(gallery["properties"]["count"]["type"], "integer");
    assert_eq!(gallery["required"], json!(["profile_id", "prompt"]));
    assert_eq!(
        schema("set_model_thinking")["properties"]["enabled"]["type"],
        "boolean"
    );
}

fn listen_on(paths: &AppPaths) {
    if !crate::speech::os_speech_available() {
        let runners = crate::runners::load_installed(paths).unwrap();
        if crate::runners::installed_runner(&runners, "llama.cpp").is_err() {
            install(paths, "llama.cpp", "listener", ModelFormat::Gguf, &[]);
        }
        let dir = paths.speech_dir().join("local");
        std::fs::create_dir_all(&dir).unwrap();
        for file in [
            "cohere-transcribe-2.0-nano-Q8_0.gguf",
            "mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf",
        ] {
            std::fs::write(dir.join(file), b"GGUF").unwrap();
        }
    }
}

fn route(machine: &Machine, kind: JobKind) -> routes::RouteView {
    machine
        .view()
        .routes
        .into_iter()
        .find(|route| route.kind == kind)
        .unwrap()
}

fn tool_turn(runtime: &Runtime, model: &str) -> Result<crate::tool_chat::ToolReply> {
    let mut chat = crate::tool_chat::ToolChat {
        messages: vec![crate::tool_chat::message("user", "Status?")],
        tools: crate::mcp::tool_schemas(),
        ..Default::default()
    };
    runtime.generate_tools(
        model,
        runtime.settings().unwrap(),
        "Status?",
        &mut chat,
        &mut |_| Ok(()),
    )
}

#[test]
fn chosen_computers_run_each_kind_of_work() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    assert_eq!(a.view().routes.len(), routes::KINDS.len());
    assert!(a
        .view()
        .routes
        .iter()
        .all(|route| route.machine.is_empty() && route.available));
    pair(&a, &b);
    assert!(route(&a, JobKind::Vision).choices.is_empty());
    assert!(act(
        a.paths(),
        NetworkAction::Route {
            kind: JobKind::Vision,
            id: b.id()
        }
    )
    .is_err());
    assert!(act(
        a.paths(),
        NetworkAction::Route {
            kind: JobKind::Text,
            id: "x".into()
        }
    )
    .is_err());

    let settings = b.runtime.settings().unwrap();
    install(
        b.paths(),
        &settings.runtime_vision,
        "seer",
        ModelFormat::Vision,
        &["model.gguf", "mmproj.gguf"],
    );
    install(
        b.paths(),
        "embed-runner",
        "embed-e5",
        ModelFormat::Embedding,
        &["onnx/model.onnx"],
    );
    install(
        b.paths(),
        &settings.runtime_gguf,
        "talker",
        ModelFormat::Gguf,
        &[],
    );
    install(
        b.paths(),
        &settings.runtime_gguf,
        "other",
        ModelFormat::Gguf,
        &[],
    );
    let mut theirs = b.runtime.settings().unwrap();
    theirs.conversation_model_id = "other".into();
    b.runtime.save_settings(theirs).unwrap();
    // Both computers choose each other: work sent to Beta stays on Beta.
    b.act(NetworkAction::Route {
        kind: JobKind::Text,
        id: a.id(),
    });
    listen_on(b.paths());
    listen_on(a.paths());
    a.act(NetworkAction::Refresh);

    let pick = |wanted| routes::available_model(a.paths(), JobKind::Text, wanted);
    a.act(NetworkAction::Route {
        kind: JobKind::Text,
        id: b.id(),
    });
    assert_eq!(
        a.runtime.settings().unwrap().conversation_model_id,
        a.remote(&b, "talker")
    );
    let other = a.remote(&b, "other");
    let mut chosen = a.runtime.settings().unwrap();
    chosen.conversation_model_id = other.clone();
    chosen.conversation_setup_id.clear();
    a.runtime.save_settings(chosen).unwrap();
    assert_eq!(pick(Some("talker")), Some(other.clone()));
    assert_eq!(pick(Some(&other)), Some(other.clone()));
    assert_eq!(pick(Some(&a.remote(&b, "talker"))), None);

    for kind in routes::KINDS {
        a.act(NetworkAction::Route { kind, id: b.id() });
        let shown = route(&a, kind);
        assert_eq!(
            (shown.machine, shown.available, shown.choices),
            (b.id(), true, vec![b.id()])
        );
    }
    assert_eq!(speech_machine(a.paths()), Some(b.id()));

    let last = || a.view().last_job.unwrap().kind;
    let reply = a.runtime.generate(text("mock-chat", "Hello")).unwrap();
    assert_eq!(reply.model_id, a.remote(&b, "other"));
    tool_turn(&a.runtime, "mock-chat").unwrap();
    assert_eq!(last(), JobKind::Text);

    let user = a
        .runtime
        .save_profile(serde_json::from_value(json!({"kind": "user", "name": "Ana"})).unwrap())
        .unwrap();
    let ai = a
        .runtime
        .save_profile(serde_json::from_value(json!({"kind": "ai", "name": "Bo"})).unwrap())
        .unwrap();
    let chat = a.runtime.start_chat(&user.id, &ai.id).unwrap();
    let answered = a.runtime.send_chat(&chat.id, "Hello Bo").unwrap();
    assert!(answered
        .messages
        .iter()
        .any(|message| message.role == "assistant"));
    assert_eq!(a.view().last_job.unwrap().model, "other");

    let image = a.runtime.generate_image(media(None)).unwrap();
    assert_eq!(image.model_id, a.remote(&b, "mock-image"));
    assert_eq!(
        a.runtime
            .generate_gallery_images(&ai.id, "harbor", "harbor", None, 2)
            .unwrap()
            .len(),
        2
    );
    crate::mcp::call(
        &a.runtime,
        "generate_gallery_image",
        &json!({"profile_id": ai.id, "prompt": "pier"}),
        false,
    )
    .unwrap();
    assert_eq!(last(), JobKind::Image);
    let audio = a.runtime.generate_audio(media(None)).unwrap();
    assert_eq!(audio.model_id, a.remote(&b, "mock-audio"));

    let mut look = text("mock-chat", "What is this?");
    look.image_path = Some(image.path.to_string_lossy().into());
    assert_eq!(
        a.runtime.generate(look.clone()).unwrap().model_id,
        a.remote(&b, "seer")
    );
    assert_eq!(
        a.runtime
            .generate_stream(look.clone(), |_| Ok(()))
            .unwrap()
            .model_id,
        a.remote(&b, "seer")
    );
    a.runtime
        .set_profile_avatar(&ai.id, image.path.to_str().unwrap())
        .unwrap();
    a.runtime.request_chat_image(&chat.id).unwrap();

    let mut wav = b"RIFF".to_vec();
    wav.resize(64, 0);
    assert_eq!(
        a.runtime.transcribe_recording(&wav).unwrap().text,
        "heard words"
    );
    assert_eq!(last(), JobKind::Speech);

    let embedder = crate::embed_runtime::memory_embedder(a.paths())
        .unwrap()
        .unwrap();
    assert_eq!(embedder.model_id(), a.remote(&b, "embed-e5"));
    assert!(!embedder.embed("harbor").unwrap().is_empty());
    assert!(!embedder.embed_query("harbor").unwrap().is_empty());
    assert!(!embedder.embed_passage("harbor").unwrap().is_empty());
    assert!(embedder.embed_passages(&[]).unwrap().is_empty());
    assert_eq!(
        embedder.embed_passages(&["harbor".into()]).unwrap().len(),
        1
    );
    assert!(!a.runtime.memory_embedding_plan().unwrap().needed);
    a.runtime.ensure_memory_embedding().unwrap();
    assert!(a.runtime.reindex_embeddings(None).unwrap() > 0);
    assert!(a.view().fallback.is_none());

    // A busy computer hands the work back to this one.
    let held = b
        .service
        .take_turn(&AtomicBool::new(false), &mut |_| {})
        .unwrap();
    assert_eq!(
        a.runtime
            .generate(text("mock-chat", "Hello"))
            .unwrap()
            .model_id,
        "mock-chat"
    );
    let fallback = a.view().fallback.unwrap();
    assert_eq!(
        (fallback.kind, fallback.machine.as_str(), fallback.busy),
        (JobKind::Text, "Beta", true)
    );
    tool_turn(&a.runtime, "mock-chat").unwrap();
    assert_eq!(a.view().fallback.unwrap().id, fallback.id);
    a.runtime.send_chat(&chat.id, "Hello again").unwrap();
    assert!(!is_remote(
        &a.runtime.generate_image(media(None)).unwrap().model_id
    ));
    assert!(!is_remote(
        &a.runtime.generate_audio(media(None)).unwrap().model_id
    ));
    a.runtime.transcribe_recording(&wav).unwrap();
    assert_eq!(a.view().fallback.unwrap().kind, JobKind::Speech);
    assert!(a.runtime.generate(look.clone()).is_err());
    assert_eq!(a.view().fallback.unwrap().kind, JobKind::Vision);
    embedder.embed_query("harbor").unwrap();
    assert_eq!(embedder.model_id(), crate::embed::MOCK_EMBED_MODEL_ID);
    embedder.embed("harbor").unwrap();
    let lonely = crate::app::RoutedEmbedder::new(
        crate::app::RemoteEmbedder {
            paths: a.paths().clone(),
            id: a.remote(&b, "embed-e5"),
        },
        None,
    );
    assert!(crate::embed::Embedder::embed(&lonely, "harbor").is_err());
    drop(held);
    wait_for("queue cleared", || b.view().jobs.is_empty());

    let same = crate::app::RoutedEmbedder::new(
        crate::app::RemoteEmbedder {
            paths: a.paths().clone(),
            id: a.remote(&b, "embed-e5"),
        },
        Some(Box::new(crate::embed::HashEmbedder {
            model_id: "embed-e5".into(),
        })),
    );
    assert_eq!(crate::embed::Embedder::model_id(&same), "embed-e5");

    // An offline computer stays chosen and shows as unavailable.
    shutdown(b.paths());
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        a.runtime
            .generate(text("mock-chat", "Hello"))
            .unwrap()
            .model_id,
        "mock-chat"
    );
    assert!(!a.view().fallback.unwrap().busy);
    a.act(NetworkAction::Refresh);
    let shown = route(&a, JobKind::Image);
    assert_eq!((shown.machine, shown.available), (b.id(), false));
    assert!(shown.choices.is_empty());
    assert!(!is_remote(
        &a.runtime.generate_image(media(None)).unwrap().model_id
    ));
    crate::embed_runtime::memory_embedder(a.paths())
        .unwrap()
        .unwrap();
    assert_eq!(a.view().fallback.unwrap().kind, JobKind::Embedding);
    assert_ne!(a.runtime.speech_plan().unwrap().engine, "remote");
    a.act(NetworkAction::Route {
        kind: JobKind::Audio,
        id: String::new(),
    });
    assert!(route(&a, JobKind::Audio).machine.is_empty());
    forget(a.paths(), &b.id()).unwrap();
    assert!(a.view().routes.iter().all(|route| route.machine.is_empty()));
}

#[test]
fn routes_fall_back_partway_through_an_image_batch() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    pair(&a, &b);
    a.act(NetworkAction::Route {
        kind: JobKind::Image,
        id: b.id(),
    });
    let mut settings = a.runtime.settings().unwrap();
    settings.image_seed = 7;
    a.runtime.save_settings(settings).unwrap();
    let mut held = None;
    let made = a
        .runtime
        .image_batch(media(None), 3, &mut |_| {
            if held.is_none() {
                held = Some(
                    b.service
                        .take_turn(&AtomicBool::new(false), &mut |_| {})
                        .unwrap(),
                );
            }
            Ok(())
        })
        .unwrap();
    let remote: Vec<bool> = made
        .iter()
        .map(|image| is_remote(&image.model_id))
        .collect();
    assert_eq!(remote, [true, false, false]);
    drop(held);
}

#[test]
fn helper_tools_choose_job_machines() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    pair(&a, &b);
    let call =
        |name: &str, args: serde_json::Value| crate::mcp::call(&a.runtime, name, &args, false);
    call("set_job_machine", json!({"kind": "image", "id": "beta"})).unwrap();
    assert_eq!(route(&a, JobKind::Image).machine, b.id());
    call("set_job_machine", json!({"kind": "text", "id": b.id()})).unwrap();
    let listed: serde_json::Value =
        serde_json::from_str(&call("list_job_machines", json!({})).unwrap()).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 6);
    assert_eq!(listed[0]["machine"], b.id());
    call("set_job_machine", json!({"kind": "text"})).unwrap();
    assert!(route(&a, JobKind::Text).machine.is_empty());
    assert!(call("set_job_machine", json!({"kind": "video"})).is_err());
}

#[test]
fn chosen_remote_models_decide_where_work_runs() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    pair(&a, &b);
    let settings = b.runtime.settings().unwrap();
    install(
        b.paths(),
        &settings.runtime_vision,
        "seer",
        ModelFormat::Vision,
        &["model.gguf", "mmproj.gguf"],
    );
    install(
        b.paths(),
        &settings.runtime_gguf,
        "talker",
        ModelFormat::Gguf,
        &[],
    );
    install(
        b.paths(),
        "embed-runner",
        "embed-e5",
        ModelFormat::Embedding,
        &["onnx/model.onnx"],
    );
    a.act(NetworkAction::Refresh);
    let call =
        |name: &str, args: serde_json::Value| crate::mcp::call(&a.runtime, name, &args, false);

    let voice = a.remote(&b, "mock-audio");
    call("select_model", json!({"type": "audio", "model_id": voice})).unwrap();
    assert_eq!(route(&a, JobKind::Audio).machine, b.id());
    assert_eq!(
        a.runtime
            .generate_audio(media(Some("mock-audio".into())))
            .unwrap()
            .model_id,
        voice
    );
    assert!(call(
        "select_model",
        json!({"type": "audio", "model_id": "mock-chat"})
    )
    .is_err());
    call(
        "select_model",
        json!({"type": "audio", "model_id": "mock-audio"}),
    )
    .unwrap();
    assert!(route(&a, JobKind::Audio).machine.is_empty());

    // A Conversation model that reads images also decides where image recognition runs.
    let seer = a.remote(&b, "seer");
    call("use_conversation_model", json!({"model_id": seer})).unwrap();
    assert_eq!(route(&a, JobKind::Vision).machine, b.id());
    assert_eq!(
        routes::available_model(a.paths(), JobKind::Vision, None),
        Some(seer)
    );
    call("use_conversation_model", json!({"model_id": "mock-chat"})).unwrap();
    assert!(route(&a, JobKind::Vision).machine.is_empty());

    // A saved computer from an older version becomes a model chosen on it.
    let setup = a
        .runtime
        .save_setup(
            serde_json::from_value(
                json!({"name": "Mine", "model_id": "mock-chat", "memory_extraction": true}),
            )
            .unwrap(),
        )
        .unwrap();
    let mut mine = a.runtime.settings().unwrap();
    mine.conversation_setup_id = setup.id;
    mine.image_generation_model_id = a.remote(&b, "mock-image");
    a.runtime.save_settings(mine).unwrap();
    crate::thinking::save(a.paths(), "talker", true).unwrap();
    update_store(a.paths(), |stored| {
        for kind in [
            JobKind::Text,
            JobKind::Image,
            JobKind::Audio,
            JobKind::Embedding,
            JobKind::Vision,
        ] {
            stored.routes.insert(kind, b.id());
        }
        stored.routes.insert(JobKind::Speech, "gone".into());
        Ok(())
    })
    .unwrap();
    resume(a.paths()).unwrap();
    assert!(load(a.paths()).unwrap().routes.is_empty());
    let migrated = a.runtime.settings().unwrap();
    let talker = a.remote(&b, "talker");
    assert_eq!(migrated.conversation_model_id, talker);
    assert!(migrated.conversation_chosen && crate::thinking::saved(a.paths(), &talker));
    let kept = crate::setups::setup_by_id(a.paths(), &migrated.conversation_setup_id).unwrap();
    assert_eq!(
        (
            kept.model_id.as_str(),
            kept.name.as_str(),
            kept.memory_extraction
        ),
        (talker.as_str(), "Mine", true)
    );
    assert_eq!(
        migrated.image_generation_model_id,
        a.remote(&b, "mock-image")
    );
    assert_eq!(migrated.audio_model_id, voice);
    assert_eq!(migrated.embedding_model_id, a.remote(&b, "embed-e5"));
    assert_eq!(migrated.image_recognition_model_id, a.remote(&b, "seer"));

    // Offline work stays here, and the chosen remote models remain saved.
    shutdown(b.paths());
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        a.runtime.generate_audio(media(None)).unwrap().model_id,
        "mock-audio"
    );
    let mut external = a.runtime.settings().unwrap();
    external.use_mock = false;
    external.save(a.paths()).unwrap();
    if !crate::mock::mock_requested() {
        assert!(crate::embed_runtime::memory_embedder(a.paths())
            .unwrap()
            .is_none());
        install(
            a.paths(),
            "embed-runner",
            "embed-here",
            ModelFormat::Embedding,
            &["onnx/model.onnx"],
        );
        let kept = crate::embed_runtime::ensure_memory_embedding(a.paths(), &Down)
            .unwrap()
            .unwrap();
        assert_eq!(kept.id, "embed-here");
        assert_eq!(
            a.runtime.settings().unwrap().embedding_model_id,
            migrated.embedding_model_id
        );
    }
    external.use_mock = true;
    external.save(a.paths()).unwrap();
    call("set_job_machine", json!({"kind": "text"})).unwrap();
    assert_eq!(
        a.runtime.settings().unwrap().conversation_model_id,
        "mock-chat"
    );
    assert!(routes::fallback_model(a.paths(), JobKind::Speech, &talker).is_none());
}

#[test]
fn local_network_is_a_provider() {
    let port = free_udp();
    let a = Machine::new("Alpha", port);
    let b = Machine::new("Beta", port);
    pair(&a, &b);
    let call =
        |name: &str, args: serde_json::Value| crate::mcp::call(&a.runtime, name, &args, true);
    let registered = || {
        crate::providers::registry::providers(a.paths())
            .unwrap()
            .into_iter()
            .find(|item| item.id == "network")
    };
    crate::providers::status(a.paths()).unwrap();
    let provider = registered().unwrap();
    assert_eq!(provider.kind, "network");
    assert!(!provider.supported.contains(&"guard"));
    for kind in &provider.supported {
        call(
            "search_type_models",
            json!({"type": kind, "provider": "network"}),
        )
        .unwrap();
    }
    let found = call(
        "search_type_models",
        json!({"type": "image_generation", "provider": "network", "query": "beta"}),
    )
    .unwrap();
    let image = a.remote(&b, "mock-image");
    assert!(found.contains(&image) && found.contains("remote"));
    call(
        "use_provider_model",
        json!({"type": "image_generation", "model_id": image}),
    )
    .unwrap();
    assert!(call(
        "use_provider_model",
        json!({"type": "audio", "model_id": image})
    )
    .is_err());
    assert!(call(
        "use_provider_model",
        json!({"type": "guard", "model_id": image})
    )
    .is_err());
    assert!(shared_for(a.paths(), "guard").is_empty());
    call("remove_provider", json!({"provider": "network"})).unwrap();
    assert!(!a.view().enabled && registered().is_none());
    assert_eq!(a.view().allowed.len(), 1);
    assert!(a
        .runtime
        .settings()
        .unwrap()
        .image_generation_model_id
        .is_empty());
    assert!(shared_for(a.paths(), "conversation").is_empty());
    call("add_provider", json!({"provider": "network"})).unwrap();
    let off = call(
        "search_type_models",
        json!({"type": "conversation", "provider": "network"}),
    )
    .unwrap();
    assert!(off.contains("turn on model sharing first"));
    call("remove_provider", json!({"provider": "network"})).unwrap();
    let home = a.paths().clone();
    start(a.paths(), Arc::new(move || runtime(&home)), port, 0).unwrap();
    call("set_model_sharing", json!({"enabled": true})).unwrap();
    assert!(registered().is_some());
}
