use super::*;

fn effect() -> Result<Page> {
    Page::new(
        Kind::Effect,
        "巡星",
        &serde_json::from_slice::<Value>(WISP)?,
    )
}
fn app(dir: &Path) -> Result<Application> {
    let mut studio = Studio::fresh()?;
    studio.root = dir.join("MCFX");
    Ok(Application::attach(studio, Store::new(dir.join("records"))))
}

#[test]
fn process_exit_leaves_only_completed_drafts_recoverable() -> Result<()> {
    // Exit the test subprocess without eframe's on_exit, destructors or a
    // manual unlock. Verify that the kernel lock is enough for crash recovery.
    const KEY: &str = "MCFX_TEST_INTERRUPTED_SNAPSHOT";
    if let Some(root) = std::env::var_os(KEY) {
        let mut a = app(Path::new(&root))?;
        a.editor.saved.clear();
        a.editor.perf.policy.commands = 567;
        a.editor.seek(39);
        a.checkpoint(false)?;
        a.poll(true);
        assert!(a.store.as_ref().unwrap().pending());
        std::process::exit(81);
    }
    let dir = test_directory("recovery-exit")?;
    // Another cargo invocation can replace an in-use test binary. Linux then
    // appends " (deleted)" to current_exe(). Re-exec the live inode so the
    // crash simulation runs exactly the same revision as its parent.
    #[cfg(target_os = "linux")]
    let executable = Path::new("/proc/self/exe");
    #[cfg(not(target_os = "linux"))]
    let executable = std::env::current_exe()?;
    let code = std::process::Command::new(executable)
        .args([
            "--exact",
            "studio::recovery::tests::process_exit_leaves_only_completed_drafts_recoverable",
        ])
        .env(KEY, &dir)
        .status()?
        .code();
    assert_eq!(code, Some(81));
    let mut a = app(&dir)?;
    assert!(a.open);
    assert_eq!(a.entries.len(), 1);
    let path = &a.entries[0].path;
    let page = a.store.as_ref().unwrap().read(path)?.remove(0);
    a.editor.recover(&page)?;
    assert!(a.editor.dirty());
    assert_eq!(a.editor.perf.policy.commands, 567);
    assert_eq!(a.editor.tick, 39);
    assert!(a.editor.workspace.project.is_none());
    assert!(!dir.join("MCFX").exists());
    a.store.as_ref().unwrap().archive(path)?;
    assert!(!app(&dir)?.open);
    a.editor.save_current(false)?;
    assert!(!a.editor.dirty());
    let copy = dir.join("MCFX/projects/wisp-001.mcfx.json");
    assert_eq!(Policy::beside(&copy)?.commands, 567);
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn active_other_window_is_not_a_crash_and_clean_exit_preserves_history() -> Result<()> {
    let dir = test_directory("recovery-two")?;
    let mut a = app(&dir)?;
    a.editor.saved.clear();
    let ctx = egui::Context::default();
    a.maintain(&ctx);
    a.poll(true);
    a.editor.seek(27);
    a.checkpoint(false)?;
    a.poll(true);
    let other = app(&dir)?;
    assert!(!other.open);
    assert_eq!(other.entries.len(), 1);
    assert!(other.entries[0].locked);
    assert!(
        other
            .store
            .as_ref()
            .unwrap()
            .archive(&other.entries[0].path)
            .is_err()
    );
    a.close();
    let done = app(&dir)?;
    assert!(!done.open);
    assert!(!done.entries[0].draft);
    assert_eq!(
        done.store.as_ref().unwrap().read(&done.entries[0].path)?[0].title,
        "巡星"
    );
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn nested_scene_snapshot_includes_sources_and_rejects_missing_dependencies() -> Result<()> {
    let mut doc = mcfx::scene::Scene::empty("test");
    doc.clips.push(mcfx::scene::Clip::new("wisp", 80));
    let mut page = Page::new(Kind::Scene, "场景", &doc)?;
    page.sources.insert(
        "wisp".into(),
        (String::from_utf8(WISP.to_vec())?, Policy::default()),
    );
    page.tick = 47;
    let mut parent = Studio::fresh()?;
    parent.recover(&page)?;
    assert!(parent.changed());
    let mut child = Studio::fresh()?;
    child.parent = Some(Box::new(parent));
    let mut pages = vec![];
    child.recovery_pages(&mut pages)?;
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[1].tick, 47);
    assert_eq!(pages[1].sources["wisp"].0.as_bytes(), WISP);
    let mut next = Studio::fresh()?;
    pages[1].sources.clear();
    assert!(next.recover(&pages[1]).is_err());
    assert!(next.workflow.is_none());
    next.recover(&pages[0])?;
    assert!(next.recover(&page).is_err());
    assert!(next.dirty());
    Ok(())
}
#[test]
fn retained_snapshots_round_trip_specialized_editors() -> Result<()> {
    // A cross-built Windows test binary cannot read its WSL manifest path.
    let examples = std::env::var_os("MCFX_TEST_EXAMPLES")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples"));
    for name in [
        "melee/mchaseo.melee.json",
        "bounds/bseekr.trial.json",
        "accord/acombof.accord.json",
        "breach/brmulti.skill.json",
        "chain/blade.flight.json",
        "practice/lane.practice.json",
        "eclipse.battle.json",
    ] {
        let mut prev = Studio::fresh()?;
        prev.workflow(Some(examples.join(name)))?;
        let mut pages = vec![];
        prev.recovery_pages(&mut pages)?;
        let mut restored = Studio::fresh()?;
        restored.recover(&pages[0])?;
        assert!(restored.changed(), "{name}");
        let mut check = vec![];
        restored.recovery_pages(&mut check)?;
        assert_eq!(pages[0].body, check[0].body, "{name}");
    }
    Ok(())
}
#[test]
fn quota_prunes_only_closed_snapshots_and_corruption_keeps_the_editor_intact() -> Result<()> {
    let dir = test_directory("recovery-rotation")?;
    let mut one = Store::new(dir.clone());
    let mut other = Store::new(dir.clone());
    let unrelated = dir.join("user.snap");
    fs::write(&unrelated, b"unrelated")?;
    one.write(vec![effect()?], false)?;
    for _ in 0..24 {
        other.write(vec![effect()?], true)?;
    }
    let entries = other.list()?;
    assert_eq!(entries.len(), 16);
    assert!(entries.iter().any(|e| e.draft && e.locked));
    let path = &entries.iter().find(|e| !e.draft).unwrap().path;
    let mut data = fs::read(path)?;
    data.pop();
    fs::write(path, &data)?;
    assert!(other.read(path).is_err());
    let mut editor = Studio::fresh()?;
    let mut page = effect()?;
    page.body = "{}".into();
    let previous = editor.snapshot.clone();
    assert!(editor.recover(&page).is_err());
    assert_eq!(editor.snapshot, previous);
    assert_eq!(fs::read(&unrelated)?, b"unrelated");
    one.finish()?;
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn atomic_install_never_replaces_an_existing_file_and_detects_space_pressure() -> Result<()> {
    let dir = test_directory("recovery-install")?;
    let path = dir.join("main.mcfx.json");
    install_new(&path, WISP)?;
    assert_eq!(
        install_new(&path, b"no").unwrap_err().kind(),
        std::io::ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read(&path)?, WISP);
    assert_eq!(fs::read_dir(&dir)?.count(), 1);
    assert!(reserve(&dir.join("output"), u64::MAX).is_err());
    fs::remove_dir_all(dir)?;
    Ok(())
}
