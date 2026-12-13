//! End-to-end test of the generation pipeline with a mock AI (tests/mock_ollama.py) and a Gradle test
//! double (tests/stub_gradlew.sh). It checks the orchestration: spec → project → AI screens → build error
//! → targeted AI fix → rebuild → validation, plus AI modifications (acceptance test E).
//!
//! Real Kotlin compilation and real APK verification are covered by the CI workflow
//! (.github/workflows/ci.yml), which builds every template with the real Android SDK.
use las_lib::android::spec::UserConfig;
use las_lib::config::Settings;
use las_lib::db::Db;
use las_lib::pipeline::{Engine, Event};
use std::path::Path;
use std::process::{Child, Command};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

struct Mock(Child);
impl Drop for Mock {
    fn drop(&mut self) { let _ = self.0.kill(); }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

#[test]
fn generation_fix_loop_validation_and_modification() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    std::env::set_var("LAS_DATA_DIR", &data);
    std::env::set_var("LAS_CONFIG_DIR", tmp.path().join("config"));
    std::env::set_var("LAS_ALLOW_ROOT_FOR_TESTS", "1");
    // wrapper template = the Gradle test double
    let tpl = data.join("gradle-wrapper-template");
    std::fs::create_dir_all(&tpl).unwrap();
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    std::fs::copy(here.join("stub_gradlew.sh"), tpl.join("gradlew")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(tpl.join("gradlew"), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let port = free_port();
    let _mock = Mock(Command::new("python3").arg(here.join("mock_ollama.py")).arg(port.to_string())
        .env("MOCK_LOG", tmp.path().join("mock.jsonl")).spawn().expect("python3 is needed for this test"));
    std::thread::sleep(std::time::Duration::from_millis(600));

    let s = Settings {
        projects_dir: tmp.path().join("AndroidProjects"),
        builds_dir: tmp.path().join("AndroidProjects/Builds"),
        sdk_dir: tmp.path().join("no-sdk"),
        ollama_url: format!("http://127.0.0.1:{port}"),
        provider: "ollama".into(),
        model: "mock-coder:7b".into(),
        retry_limit: 3,
        ..Default::default()
    };
    std::fs::create_dir_all(&s.projects_dir).unwrap();
    let events: Arc<Mutex<Vec<Event>>> = Arc::new(Mutex::new(vec![]));
    let ev2 = events.clone();
    let eng = Engine {
        settings: s,
        db: Arc::new(Db::open(&tmp.path().join("db.sqlite")).unwrap()),
        emit: Arc::new(move |e| ev2.lock().unwrap().push(e)),
        job: "test".into(),
        cancel: Arc::new(AtomicBool::new(false)),
    };
    let rt = tokio::runtime::Runtime::new().unwrap();

    // ---- Stage 1 + 2
    let prompt = "Create a simple but beautiful native Android to-do application with a dashboard, add/edit/delete/complete/filter tasks and local persistence. Modern dark theme.";
    let proposal = rt.block_on(eng.propose_spec(prompt, &UserConfig::default())).expect("spec");
    assert_eq!(proposal.spec.name, "Todo Test");
    assert_eq!(proposal.spec.package, "com.example.todotest");
    assert!(proposal.spec.screen("TaskEdit").is_some());

    // ---- Stages 3-10
    let report = rt.block_on(eng.generate(proposal.spec.clone(), prompt, None, true, "debug")).expect("generate");
    let dir = Path::new(&report.project_dir).to_path_buf();
    // the deliberate compile error was found, fixed by the AI and the project rebuilt
    assert_eq!(report.attempts, 2, "events: {:?}", events.lock().unwrap().iter().filter(|e| e.kind != "token").map(|e| format!("{} {} {}", e.stage, e.status, e.message)).collect::<Vec<_>>());
    let dash = std::fs::read_to_string(dir.join("app/src/main/java/com/example/todotest/ui/screens/DashboardScreen.kt")).unwrap();
    assert!(!dash.contains("UndefinedThing"));
    assert!(report.screens.iter().all(|s| s.source == "ai"), "{:?}", report.screens);
    // Without aapt2/apksigner the file cannot be verified, so the result must NOT be SUCCESS.
    assert_eq!(report.status, "FAILED");
    let v = report.validation.as_ref().expect("validation ran");
    assert!(!v.valid);
    assert!(v.checks.iter().any(|c| c.name.starts_with("Inspected with aapt2") && c.status == "skipped"));
    assert!(v.checks.iter().any(|c| c.name == "Valid ZIP archive" && c.status == "passed"));
    assert!(report.delivery.is_none(), "an unverified file must never be delivered as the APK");
    // self-repair: diagnosed, logged, explained in plain language
    let fixed = report.repair_log.iter().find(|e| e.action == "fixed" && e.file.ends_with("DashboardScreen.kt")).expect("repair logged");
    assert!(fixed.causes.contains(&"UnknownName".to_string()), "{:?}", fixed.causes);
    assert!(report.repairs.iter().any(|r| r.contains("Dashboard") && r.contains("repaired")), "{:?}", report.repairs);
    assert!(dir.join(".las/repair-log.json").exists());
    let plain: Vec<String> = events.lock().unwrap().iter().filter(|e| e.kind == "explain").map(|e| e.message.clone()).collect();
    assert!(plain.iter().any(|m| m.contains("“Dashboard” screen uses something that doesn't exist")), "{plain:?}");
    assert!(plain.iter().all(|m| !m.contains("Unresolved") && !m.contains(".kt")), "{plain:?}");
    // reliability checks ran; the unverifiable file is reported as "compiled", not as verified
    assert!(report.project_checks.iter().any(|c| c.name.starts_with("Every screen can be reached") && c.status == "passed"));
    assert_eq!(report.quality.level, "compiled");
    assert_eq!(report.model, "mock-coder:7b");
    let stats = eng.db.model_stats().unwrap();
    assert_eq!(stats[0]["model"], "mock-coder:7b");
    // persistence layer and project files exist
    for f in ["app/build.gradle.kts", "gradlew", "app/src/main/java/com/example/todotest/data/TaskRepository.kt", ".las/spec.json", ".git"] {
        assert!(dir.join(f).exists(), "missing {f}");
    }

    // ---- Acceptance test E: modification
    let id = report.project_id.clone();
    let edit = rt.block_on(eng.modify(&id, "Change the app's primary color to blue and add a statistics screen.")).expect("modify");
    assert!(edit.changed_files.iter().any(|f| f.ends_with("StatisticsScreen.kt")), "{:?}", edit.changed_files);
    let colors = std::fs::read_to_string(dir.join("app/src/main/java/com/example/todotest/ui/theme/Color.kt")).unwrap();
    assert!(colors.contains("0xFF1E66F5"), "primary color changed");
    let nav = std::fs::read_to_string(dir.join("app/src/main/java/com/example/todotest/navigation/Navigation.kt")).unwrap();
    assert!(nav.contains("StatisticsScreen(nav,"));
    assert!(edit.commit.is_some(), "change recorded in history");
    let spec = las_lib::pipeline::edit::load_spec(&dir).unwrap();
    let r2 = rt.block_on(eng.build_and_deliver(&id, &dir, &spec, "debug", true, edit.fallbacks.clone(), edit.screens.clone(), vec![])).unwrap();
    assert_eq!(r2.attempts, 1, "the modified project builds at the first attempt");
    // ---- Natural-language change from the preview
    let edit = rt.block_on(eng.modify(&id, "Make the background dark blue and put the settings button at the top right")).expect("preview change");
    let colors = std::fs::read_to_string(dir.join("app/src/main/java/com/example/todotest/ui/theme/Color.kt")).unwrap();
    assert!(colors.contains("background = Color(0xFF0B1E3F)"), "background color applied");
    let dash = std::fs::read_to_string(dir.join("app/src/main/java/com/example/todotest/ui/screens/DashboardScreen.kt")).unwrap();
    assert!(dash.contains("actions = { IconButton(onClick = { nav.open(Routes.Settings) })"), "settings button added top right");
    assert!(edit.changed_files.iter().any(|f| f.ends_with("DashboardScreen.kt")));
    let history = rt.block_on(las_lib::pipeline::history::log(&dir, &eng.settings)).unwrap();
    assert!(history.len() >= 3, "{}", history.len());

    // ---- Model benchmark runs end to end and is stored for comparison
    let b = rt.block_on(eng.benchmark("mock-coder:7b", false)).expect("benchmark");
    assert_eq!(b.tasks.len(), 3);
    assert!(b.planning >= 70.0, "valid spec JSON scores well: {}", b.planning);
    assert!(b.compose < 100.0, "the mock does not implement the requested changes");
    assert!(b.tokens_per_second > 0.0 || !b.tokens_exact);
    assert_eq!(eng.db.benchmarks().unwrap()[0]["model"], "mock-coder:7b");
}
