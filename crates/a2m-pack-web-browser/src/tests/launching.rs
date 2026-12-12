//! Finding, starting, owning, and stopping a browser.

use a2m_core::Availability;

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn with_no_browser_the_failure_is_named_and_nothing_starts() {
    let settings = BrowserSettings::default()
        .with_program(std::env::temp_dir().join("a2m-no-such-browser-program"));
    let stand = Stand::new("none", settings, &[]);
    assert_eq!(
        stand.browsers.availability(),
        Availability::ComponentMissing
    );
    let error = stand
        .browsers
        .open(&profile("clerk"), Visibility::Background)
        .await
        .unwrap_err();
    assert_eq!(
        error,
        BrowserError::LaunchFailed(LaunchReason::NotInstalled)
    );
    assert_eq!(error.dispatch(), Dispatch::NotSent);
    let failure = error.failure().unwrap();
    assert_eq!(
        (failure.class(), failure.code()),
        (FailureClass::Busy, &codes::BROWSER_UNAVAILABLE)
    );
    stand.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_the_manifest_does_not_declare_is_not_started() {
    // The test's own program stands for one a person named in settings
    // and no manifest declares.
    let settings = BrowserSettings::default().with_program(std::env::current_exe().unwrap());
    let stand = Stand::new("undeclared", settings, &[]);
    let error = stand
        .browsers
        .open(&profile("clerk"), Visibility::Background)
        .await
        .unwrap_err();
    let failure = error.failure().unwrap();
    assert!(matches!(
        error,
        BrowserError::LaunchFailed(LaunchReason::Supervisor(_))
    ));
    assert_eq!(
        (failure.class(), failure.code()),
        (
            FailureClass::Policy,
            &a2m_provider::codes::EFFECT_NOT_DECLARED
        )
    );
    stand.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_that_is_not_a_browser_is_closed_and_leaves_nothing() {
    // Declared, started, and not a browser: it answers nothing over the
    // pipe, so the engine does not own it and ends it.
    let program = std::env::current_exe().unwrap();
    let settings = BrowserSettings::default().with_program(program.clone());
    let stand = Stand::new("substituted", settings, &[&program]);
    let error = stand
        .browsers
        .open(&profile("clerk"), Visibility::Background)
        .await
        .unwrap_err();
    assert!(
        matches!(error, BrowserError::LaunchFailed(LaunchReason::NotOwned(_))),
        "{error}"
    );
    let failure = error.failure().unwrap();
    assert_eq!(
        (failure.class(), failure.code()),
        (FailureClass::UnknownVariant, &codes::BROWSER_NOT_OWNED)
    );
    stand.end().await;
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_data_directory_that_leads_outside_the_profile_root_is_refused() {
    let program = std::env::current_exe().unwrap();
    let settings = BrowserSettings::default().with_program(program.clone());
    let stand = Stand::new("link", settings, &[&program]);
    // A link planted where the profile's folder would be made.
    let outside = stand.folder.0.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, stand.folder.0.join("profiles").join("example")).unwrap();
    let error = stand
        .browsers
        .open(&profile("clerk"), Visibility::Background)
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            BrowserError::LaunchFailed(LaunchReason::DataDirectory(_))
        ),
        "{error}"
    );
    assert_eq!(
        error.failure().unwrap().code(),
        &a2m_provider::codes::PATH_NOT_ALLOWED
    );
    // Nothing was made outside, and nothing was started.
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
    stand.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_browser_whose_digest_is_not_a_known_one_is_closed() {
    let settings =
        test_support::settings().with_known_digests(vec![Digest::of(b"another program")]);
    let stand = Stand::new("digest", settings, &[]);
    let error = stand
        .browsers
        .open(&profile("clerk"), Visibility::Background)
        .await
        .unwrap_err();
    match &error {
        BrowserError::LaunchFailed(LaunchReason::NotOwned(why)) => {
            assert!(why.contains("digest"), "{why}");
        }
        // With no browser on the machine the test fails by the named failure.
        other => {
            must::<()>(Err(other.clone()));
        }
    }
    stand.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_identities_never_share_a_process_or_a_data_directory() {
    let stand = Stand::with_browser("isolation");
    let (clerk, manager) = (profile("clerk"), profile("manager"));
    let first = stand.open(&clerk).await;
    let second = stand.open(&manager).await;
    assert_ne!(first.subsystem(), second.subsystem());
    assert!(!first.product().is_empty());
    // The same profile again is the same browser, not a second one.
    let again = stand.open(&clerk).await;
    assert_eq!(first.subsystem(), again.subsystem());
    // Two programs were started under this stand's profile root, and the
    // count of launches a test reads says so.
    let home = a2m_provider::resolved_path(&stand.folder.0).unwrap();
    assert_eq!(test_support::launches_under(&home), 2);

    let running = stand.supervisor.list();
    assert_eq!(running.len(), 2);
    assert_ne!(running[0].process, running[1].process);
    assert_ne!(running[0].place, running[1].place);
    assert!(
        running
            .iter()
            .all(|one| one.kind.as_str() == crate::BROWSER_KIND)
    );
    assert!(running.iter().all(|one| one.link == "foreign"));

    // Each has its own data directory, inside the profile root.
    assert_ne!(clerk.place(), manager.place());
    let root = stand.folder.0.join("profiles");
    for key in [&clerk, &manager] {
        let directory = key
            .place()
            .split('/')
            .fold(root.clone(), |at, part| at.join(part));
        assert!(directory.is_dir(), "{}", directory.display());
        assert!(std::fs::read_dir(&directory).unwrap().count() > 0);
    }
    let listed = stand.browsers.list();
    assert_eq!(listed.len(), 2);
    assert!(listed.iter().all(|one| one.health == BrowserHealth::Idle));

    // Closing one leaves the other running.
    assert!(stand.browsers.close(&clerk).await.complete);
    assert_eq!(stand.supervisor.list().len(), 1);
    assert_eq!(second.health(), BrowserHealth::Idle);
    assert_eq!(first.health(), BrowserHealth::Exited);
    stand.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn browsers_asked_for_at_once_start_one_after_the_other_and_all_answer() {
    // Six sets of browsers, as six tests or six packs would have, all
    // asking at the same moment.
    let stands: Vec<Stand> = (0..6)
        .map(|number| Stand::with_browser(&format!("at-once-{number}")))
        .collect();
    let clerk = profile("clerk");
    let opened = stands
        .iter()
        .map(|stand| {
            let (browsers, clerk) = (stand.browsers.clone(), clerk.clone());
            tokio::spawn(async move { browsers.open(&clerk, Visibility::Background).await })
        })
        .collect::<Vec<_>>();
    for one in opened {
        let browser = must(one.await.unwrap());
        assert_eq!(browser.health(), BrowserHealth::Idle);
    }
    // No two starts in this process were ever under way together, here or
    // in any other test of this run.
    let (most_at_once, all) = crate::browsers::starts::seen();
    assert!(all >= 6, "{all}");
    assert_eq!(most_at_once, 1);
    for stand in stands {
        stand.end().await;
    }
}

#[test]
fn a_shared_cell_gives_every_caller_the_first_caller_s_browsers() {
    let stand = Stand::new("shared", BrowserSettings::default(), &[]);
    let cell = crate::SharedBrowsers::default();
    assert!(cell.get().is_none());
    assert!(cell.observer().is_none());
    let other = cell.clone();
    let first = cell
        .get_or_create(&stand.context, BrowserSettings::default())
        .unwrap();
    let second = other
        .get_or_create(&stand.context, BrowserSettings::default())
        .unwrap();
    assert!(Arc::ptr_eq(&first.shared, &second.shared));
    assert!(Arc::ptr_eq(&first.shared, &cell.get().unwrap().shared));
    assert!(other.observer().is_some());
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_profile_folder_is_private_to_the_engine_s_user_however_it_was_left() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |folder: &Path| std::fs::metadata(folder).unwrap().permissions().mode() & 0o777;
    let stand = Stand::with_browser("private");
    let profiles = stand.folder.0.join("profiles");

    // A folder the engine makes: the process's mask would leave it open
    // to every user of the machine.
    let clerk = profile("clerk");
    stand.open(&clerk).await;
    assert_eq!(mode(&profiles.join(clerk.place())), 0o700);

    // A folder left open by an earlier version, or by a person: it is
    // closed before the browser is started on it.
    let auditor = profile("auditor");
    let left_open = profiles.join(auditor.place());
    std::fs::create_dir_all(&left_open).unwrap();
    std::fs::set_permissions(&left_open, std::fs::Permissions::from_mode(0o755)).unwrap();
    stand.open(&auditor).await;
    assert_eq!(mode(&left_open), 0o700);

    // What the browser itself writes there is its owner's alone too,
    // apart from files that hold nothing of a session.
    let mut open_to_others = Vec::new();
    let mut folders = vec![profiles.join(clerk.place())];
    while let Some(folder) = folders.pop() {
        // The browser is running: a file can be gone again, and some
        // entries are links that lead nowhere.
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(found) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if found.is_symlink() {
                continue;
            }
            if found.permissions().mode() & 0o077 != 0 {
                open_to_others.push(entry.file_name().to_string_lossy().into_owned());
            }
            if found.is_dir() {
                folders.push(path);
            }
        }
    }
    for name in &open_to_others {
        assert!(
            ![
                "Cookies",
                "Login Data",
                "Local State",
                "Preferences",
                "Web Data",
                "History"
            ]
            .iter()
            .any(|kept| name.starts_with(kept)),
            "{open_to_others:?}"
        );
    }
    stand.end().await;
}

/// A tab that is dropped is no longer counted, at once and every time. The
/// end of a tab's events, which its release causes, is heard on another
/// thread in the same moment; the count, and with it the browser's health,
/// must not depend on which comes first. Tried many times, because the
/// order is not the same each time.
#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_tab_is_no_longer_counted_whichever_thread_hears_its_end_first() {
    let stand = Stand::with_browser("released");
    let browser = stand.open(&profile("clerk")).await;
    let origins = Origins::of([&Address::new("http://127.0.0.1/").unwrap()]);
    for _ in 0..20 {
        let tab = must(browser.acting_tab(&environment(), &origins).await);
        assert_eq!(stand.browsers.list()[0].tabs, 1);
        assert_eq!(browser.health(), BrowserHealth::Busy);
        drop(tab);
        assert_eq!(stand.browsers.list()[0].tabs, 0);
        assert_eq!(browser.health(), BrowserHealth::Idle);
    }
    stand.end().await;
}

/// A listener on a loopback port of its own that stands for a proxy: it
/// counts every connection made to it and answers each with an error.
async fn stand_in_proxy() -> (String, Arc<std::sync::atomic::AtomicUsize>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = Arc::clone(&seen);
    tokio::spawn(async move {
        while let Ok((mut connection, _)) = listener.accept().await {
            counted.fetch_add(1, Ordering::SeqCst);
            let mut first = [0_u8; 512];
            let _ = connection.read(&mut first).await;
            let _ = connection
                .write_all(
                    b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await;
        }
    });
    (address, seen)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_browser_takes_no_proxy_from_the_environment_around_it() {
    // Every variable by which a browser on Linux takes a proxy, set in the
    // browser's own environment and naming a listener that stands for the
    // proxy. The page is at a name that no resolver knows: only a proxy
    // could answer for it.
    let (proxy, seen) = stand_in_proxy().await;
    let mut settings = test_support::settings();
    settings.environment_for_tests = [
        "http_proxy",
        "HTTP_PROXY",
        "https_proxy",
        "HTTPS_PROXY",
        "all_proxy",
        "ALL_PROXY",
    ]
    .into_iter()
    .map(|name| (name.to_owned(), proxy.clone().into()))
    .collect();
    let stand = Stand::new("proxy", settings, &[]);
    let browser = stand.open(&profile("clerk")).await;
    let page = Address::new("http://a2m-proxy-check.invalid/").unwrap();
    let tab = must(
        browser
            .acting_tab(&environment(), &Origins::of([&page]))
            .await,
    );
    // The page cannot be reached without a proxy; that the browser tried,
    // and how it failed, is not what is asked.
    let _ = tab.goto(&page, soon()).await;
    assert_eq!(
        seen.load(Ordering::SeqCst),
        0,
        "the browser connected to the proxy its environment named"
    );
    drop(tab);
    stand.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_launch_dropped_after_its_program_started_leaves_nothing_behind() {
    // The engine drops a driver's preparation that passes its own limit,
    // and a browser's start may be slower than that limit. A launch
    // dropped after its program started must not keep the profile's place
    // in the supervisor, or every later start of that profile is refused.
    let stall = Arc::new(crate::browsers::StallOnce::default());
    let mut stalling = test_support::settings();
    stalling.stall_after_start = Some(Arc::clone(&stall));
    let stand = Stand::new("dropped-launch", stalling, &[]);
    let clerk = profile("clerk");
    tokio::select! {
        opened = stand.browsers.open(&clerk, Visibility::Background) => {
            must(opened);
            panic!("a stalled launch finished");
        }
        () = stall.started.notified() => {}
    }
    // The launch is dropped here, as the engine's timeout drops it.

    // The next run asks the same browsers for the same profile, and the
    // profile's browser starts afresh: one browser, the one it got.
    let browser = must(stand.browsers.open(&clerk, Visibility::Background).await);
    assert_eq!(browser.health(), BrowserHealth::Idle);
    let running = stand.supervisor.list();
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].id, browser.subsystem());
    drop(browser);
    stand.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_launch_dropped_after_its_program_started_is_stopped_by_the_shutdown() {
    let stall = Arc::new(crate::browsers::StallOnce::default());
    let mut stalling = test_support::settings();
    stalling.stall_after_start = Some(Arc::clone(&stall));
    let stand = Stand::new("dropped-then-shutdown", stalling, &[]);
    let clerk = profile("clerk");
    tokio::select! {
        opened = stand.browsers.open(&clerk, Visibility::Background) => {
            must(opened);
            panic!("a stalled launch finished");
        }
        () = stall.started.notified() => {}
    }
    // Nothing opens the profile again: the shutdown finishes the stop, and
    // no subsystem and no process is left.
    stand.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_holds_the_start_gate_only_to_its_first_answer() {
    // One browser starts at a time, from the start of its program to its
    // first answer (decision 0134). Here one set's browser has answered
    // and its start goes no further; another set's browser must still
    // start, and not wait for the first one's context, locks, or notice.
    let stall = Arc::new(crate::browsers::StallOnce::default());
    let mut stalling = test_support::settings();
    stalling.stall_after_answer = Some(Arc::clone(&stall));
    let first = Stand::new("answered-then-stalled", stalling, &[]);
    let second = Stand::with_browser("starts-after-an-answer");
    let clerk = profile("clerk");
    let mut opening = {
        let (browsers, clerk) = (first.browsers.clone(), clerk.clone());
        tokio::spawn(async move { browsers.open(&clerk, Visibility::Background).await })
    };
    tokio::select! {
        opened = &mut opening => {
            must(opened.unwrap());
            panic!("a stalled start finished");
        }
        () = stall.started.notified() => {}
    }
    // Bounded by the launch deadline of a start alone: with the gate still
    // held by the first set, this start would wait for ever.
    let deadline = second.browsers.shared.settings.launch_deadline;
    let browser = must(
        tokio::time::timeout(
            deadline,
            second.browsers.open(&clerk, Visibility::Background),
        )
        .await
        .expect("the second start waited for the first after its first answer"),
    );
    assert_eq!(browser.health(), BrowserHealth::Idle);
    drop(browser);
    // The first start is dropped where it stands, and leaves nothing.
    opening.abort();
    assert!(opening.await.unwrap_err().is_cancelled());
    second.end().await;
    first.end().await;
}

/// The program in this crate's examples that stops as a browser does when
/// it cannot make its sandbox, built by `cargo test` into the `examples`
/// folder of the build profile this test runs from.
fn stops_as_it_starts() -> PathBuf {
    let name = format!("stops_as_it_starts{}", std::env::consts::EXE_SUFFIX);
    let this = std::env::current_exe().unwrap();
    let program = this
        .ancestors()
        .map(|folder| folder.join("examples").join(&name))
        .find(|program| program.is_file());
    let program = program.unwrap_or_else(|| {
        panic!(
            "no `examples/{name}` above {}: run the tests with `cargo test`, which builds the examples",
            this.display()
        )
    });
    a2m_provider::resolved_path(&program).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_browser_that_stops_as_it_starts_is_named_with_what_it_wrote() {
    // As a browser that cannot make its sandbox, run as root or under a
    // filter that refuses user namespaces: it writes why to its log file
    // and exits before it answers.
    let program = stops_as_it_starts();
    let planted = "secret-for-tests-stop-line";
    let mut settings = BrowserSettings::default().with_program(program.clone());
    settings.environment_for_tests = vec![(
        "STOP_LINE_FOR_TESTS".to_owned(),
        format!("it also wrote {planted}").into(),
    )];
    let stand = Stand::with_redactor("stops", settings, &[&program], Arc::new(Knows(planted)));
    let error = stand
        .browsers
        .open(&profile("clerk"), Visibility::Background)
        .await
        .unwrap_err();
    assert!(
        matches!(error, BrowserError::LaunchFailed(LaunchReason::Stopped(_))),
        "{error}"
    );
    assert_eq!(error.dispatch(), Dispatch::NotSent);
    let failure = error.failure().unwrap();
    assert_eq!(
        (failure.class(), failure.code()),
        (FailureClass::Busy, &codes::BROWSER_STOPPED_AT_START)
    );
    // The browser's own words, its fatal line first, without the secret.
    assert!(
        failure.message().contains(
            "It wrote: Zygote process exited prematurely with exit code 82 (setuid sandbox: failed to move to new namespaces); it also wrote [redacted]."
        ),
        "{}",
        failure.message()
    );
    assert!(!format!("{failure:?}").contains(planted));
    assert!(!error.to_string().contains(planted));
    assert!(
        failure.next_step().contains("sandbox"),
        "{}",
        failure.next_step()
    );
    // The program was closed, and a second open starts it again and reads
    // only what that start wrote.
    assert!(stand.supervisor.list().is_empty());
    let again = stand
        .browsers
        .open(&profile("clerk"), Visibility::Background)
        .await
        .unwrap_err();
    assert_eq!(again, error);
    stand.end().await;
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_browser_gone_before_its_first_request_is_written_is_named_with_what_it_wrote() {
    // The other order of the same stop: the program has written its log
    // and closed the end of its pipe it reads from before the engine
    // writes its first request, so that write fails, and the engine never
    // reads the pipe's end. The browser's words are shown all the same.
    let program = stops_as_it_starts();
    let mut settings = BrowserSettings::default().with_program(program.clone());
    settings.environment_for_tests = vec![(
        "STOP_ORDER_FOR_TESTS".to_owned(),
        "read_end_closed_first".into(),
    )];
    settings.hear_before_first_request = true;
    let stand = Stand::new("stops-unwritten", settings, &[&program]);
    let error = stand
        .browsers
        .open(&profile("clerk"), Visibility::Background)
        .await
        .unwrap_err();
    assert!(
        matches!(error, BrowserError::LaunchFailed(LaunchReason::Stopped(_))),
        "{error}"
    );
    let failure = error.failure().unwrap();
    assert_eq!(
        (failure.class(), failure.code()),
        (FailureClass::Busy, &codes::BROWSER_STOPPED_AT_START)
    );
    assert!(
        failure.message().contains(
            "It wrote: Zygote process exited prematurely with exit code 82 (setuid sandbox: failed to move to new namespaces)."
        ),
        "{}",
        failure.message()
    );
    // The program, which waited to be stopped, was stopped.
    assert!(stand.supervisor.list().is_empty());
    stand.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_browser_silent_as_it_starts_is_named_with_what_it_last_wrote() {
    // As a browser that goes silent while it starts, its pipe still open,
    // as on the hosted macOS runners of 2026-12 (decision 0556): it wrote
    // its log and answers nothing.
    let program = stops_as_it_starts();
    let planted = "secret-for-tests-silent-line";
    let mut settings = BrowserSettings::default().with_program(program.clone());
    settings.environment_for_tests = vec![
        (
            "STOP_LINE_FOR_TESTS".to_owned(),
            format!("it also wrote {planted}").into(),
        ),
        ("STOP_ORDER_FOR_TESTS".to_owned(), "silent".into()),
    ];
    settings.launch_deadline = Duration::from_secs(2);
    let stand = Stand::with_redactor(
        "silent-start",
        settings,
        &[&program],
        Arc::new(Knows(planted)),
    );
    let error = stand
        .browsers
        .open(&profile("clerk"), Visibility::Background)
        .await
        .unwrap_err();
    assert!(
        matches!(error, BrowserError::LaunchFailed(LaunchReason::NoAnswer(_))),
        "{error}"
    );
    let failure = error.failure().unwrap();
    assert_eq!(
        (failure.class(), failure.code()),
        (FailureClass::Transient, &codes::TIMEOUT)
    );
    // The silence, then the browser's own last lines, in the order it
    // wrote them, without the secret.
    assert!(
        failure.message().contains(
            "it did not answer over its pipe within 2 s, and its pipe stayed open; the first request was written to it; the last it wrote in its log: Zygote process exited prematurely with exit code 82 (setuid sandbox: failed to move to new namespaces); it also wrote [redacted]."
        ),
        "{}",
        failure.message()
    );
    assert!(!format!("{failure:?}").contains(planted));
    assert!(!error.to_string().contains(planted));
    // The program, which waited to be stopped, was stopped.
    assert!(stand.supervisor.list().is_empty());
    stand.end().await;
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_browser_silent_after_it_answered_is_a_slow_start_named_with_what_it_last_wrote() {
    // The variant the macOS runners showed: the browser answers with its
    // version and makes its context, and then does not take its first
    // lock. What it wrote after it answered is still read, so the log is
    // kept once it has answered (decision 0556), and the silence is a slow
    // start, not a program the engine cannot own (decision 0134).
    let program = stops_as_it_starts();
    let planted = "secret-for-tests-answered-line";
    let mut settings = BrowserSettings::default().with_program(program.clone());
    settings.environment_for_tests = vec![
        (
            "STOP_LINE_FOR_TESTS".to_owned(),
            format!("it also wrote {planted}").into(),
        ),
        (
            "STOP_ORDER_FOR_TESTS".to_owned(),
            "answer_then_silent".into(),
        ),
    ];
    // Room enough for the program to answer the context on a busy
    // machine; only the lock after it goes unanswered.
    settings.call_deadline = Duration::from_secs(5);
    let stand = Stand::with_redactor(
        "silent-after-answer",
        settings,
        &[&program],
        Arc::new(Knows(planted)),
    );
    let error = stand
        .browsers
        .open(&profile("clerk"), Visibility::Background)
        .await
        .unwrap_err();
    assert!(
        matches!(error, BrowserError::LaunchFailed(LaunchReason::NoAnswer(_))),
        "{error}"
    );
    let failure = error.failure().unwrap();
    assert_eq!(
        (failure.class(), failure.code()),
        (FailureClass::Transient, &codes::TIMEOUT)
    );
    assert!(
        failure.message().contains(
            "it did not take the refusal of downloads: it did not answer over its pipe within 5 s, and its pipe stayed open; the first request was written to it; the last it wrote in its log: it also wrote [redacted]; it went silent after it answered."
        ),
        "{}",
        failure.message()
    );
    assert!(!format!("{failure:?}").contains(planted));
    assert!(stand.supervisor.list().is_empty());
    stand.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_browser_keeps_its_log_while_it_runs_and_the_engine_removes_it_once_ended() {
    let stand = Stand::with_browser("log-kept");
    let clerk = profile("clerk");
    let browser = stand.open(&clerk).await;
    let log = stand
        .folder
        .0
        .join("profiles")
        .join(clerk.place())
        .join(crate::launch::LOG_FILE);
    // The engine no longer removes the log once the browser has answered
    // (decision 0556). A browser opens the file when it first writes at
    // the level it is given: on Linux and macOS it has written by now, and
    // its own file is still there. Chromium on Windows may have written
    // nothing yet, and so has no file (seen on CI's Windows runner); there
    // the test places a line itself, and what it holds is the removal once
    // the browser has ended. That the log is kept across the answer is
    // held on Linux and macOS, also by
    // `a_browser_silent_after_it_answered_is_a_slow_start_named_with_what_it_last_wrote`.
    if cfg!(windows) && !log.exists() {
        std::fs::write(
            &log,
            "[1:1:1212/000000.0:ERROR:a/b.cc:1] placed by the test\n",
        )
        .unwrap();
    }
    assert!(log.is_file(), "{}", log.display());
    drop(browser);
    assert!(stand.browsers.close(&clerk).await.complete);
    assert!(!log.exists(), "{}", log.display());
    stand.end().await;
}
